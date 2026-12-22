use std::collections::{HashMap, HashSet};

use proc_macro2::{
    Delimiter,
    Group,
    Ident,
    Literal,
    Spacing,
    Span,
    TokenStream,
    TokenTree,
};
use quote::{quote, quote_spanned};
use sqlparser::parser::ParserError;
use sqlparser::tokenizer::Location;
use syn::ext::IdentExt as _;
use syn::parse::{ParseStream, Parser};
use syn::{Expr, Lit, Token, Type};

use crate::infer::{self, Output, Primitive, Term};

#[expect(clippy::cognitive_complexity, clippy::too_many_lines)]
pub(crate) fn expand(input: TokenStream) -> syn::Result<TokenStream> {
    let mut sql = Sql {
        fragments: vec![String::new()],
        fragment_offsets: vec![0],
        binds: Vec::new(),
        output_annotations: Vec::new(),
        lookups: HashMap::new(),
        positions: HashMap::new(),
        insert_rows: Vec::new(),
        operations: HashMap::new(),
        text: String::new(),
        pieces: Vec::new(),
        is_empty: true,
        glue_next: false,
    };

    sql.push_tokens(input)?;

    let inference =
        infer::infer(&sql.text).map_err(|error| sql.parse_error(&error))?;

    let schema = Ident::new("schema", Span::mixed_site());

    // Wrong references are reported alone because they make the terms that
    // use them unknown. Those terms would add errors about their types.
    if let Some(error) = inference
        .errors
        .iter()
        .map(|(location, message)| {
            syn::Error::new(sql.span_at(*location), message)
        })
        .reduce(|mut all, error| {
            all.combine(error);
            all
        })
    {
        return Err(error);
    }

    let mut errors = Vec::new();

    // The binds are evaluated before the checks because the checks use the
    // column types of the queries bound as CTE bodies.
    let values = sql
        .binds
        .iter()
        .enumerate()
        .map(|(index, bind)| bind.evaluate(index, &inference, &schema))
        .collect::<syn::Result<Vec<_>>>()?;

    let mut checks = Vec::new();

    for (name, location) in &inference.cte_names {
        let span = sql.span_at(*location);
        if let Some(name) = identifier(name, span) {
            checks.push(no_table_named(&name, span, &schema));
        }
    }

    for cte in &inference.bound_ctes {
        let (_, tuple) = bindings(cte.bind);
        let tuple = sql.binding_at(&tuple, cte.location);
        let span = Span::mixed_site().located_at(sql.span_at(cte.location));
        let columns_of = Ident::new("columns_of", span);
        let count = Literal::usize_unsuffixed(cte.num_columns);
        let columns = (0..cte.num_columns)
            .map(|index| bound_column_binding(cte.bind, index))
            .collect::<Vec<_>>();
        let list = columns.iter().rev().fold(
            quote!(::sub60_sql::typing::Nil),
            |list, column| quote!(::sub60_sql::typing::Cons(#column, #list)),
        );
        // Each column the CTE names gets a binding without a type. Rustc infers
        // the types by matching the list of the bindings against the bound
        // query's columns.
        checks.push(quote_spanned! {span=>
            #(let #columns = ::core::marker::PhantomData;)*
            ::sub60_sql::typing::#columns_of::<_, _, #count>(&#list, #tuple);
        });
    }

    // Each place that names a column is looked up once, and the terms that use
    // it reuse its binding. Two lookups of a missing column at the same place
    // would report it twice.
    for column in &inference.columns {
        let key =
            (column.table.clone(), column.column.clone(), column.location);
        if sql.lookups.contains_key(&key) {
            continue;
        }
        let span = sql.span_at(column.location);
        if let (Some(table), Some(name)) =
            (identifier(&column.table, span), identifier(&column.column, span))
        {
            let writes = inference.writes.contains(&column.location);
            let lookup = column_type(&table, &name, span, &schema, writes);
            let binding = Ident::new(
                &format!("column_{}", sql.lookups.len()),
                Span::mixed_site(),
            );
            checks.push(quote!(let #binding = #lookup;));
            sql.lookups.insert(key, binding);
        }
    }

    // An `INSERT` without a column list looks up its table once. Each row then
    // requires the table to have as many columns as the row has values, and
    // looks up the columns through that requirement. A row with too many
    // values would otherwise also report each value without a column.
    if let Some(first) = inference.column_counts.first() {
        let span = sql.span_at(first.table_location);
        if let Some(table) = identifier(&first.table, span) {
            let table_binding = Ident::new("insert_table", Span::mixed_site());
            let lookup = table_type(&table, span, &schema);
            checks.push(quote!(let #table_binding = #lookup;));
            for (row, count) in inference.column_counts.iter().enumerate() {
                let span =
                    Span::mixed_site().located_at(sql.span_at(count.location));
                let with_columns = Ident::new("with_columns", span);
                let count = Literal::usize_unsuffixed(count.count);
                let binding = Ident::new(
                    &format!("insert_row_{row}"),
                    Span::mixed_site(),
                );
                checks.push(quote_spanned! {span=>
                    let #binding = ::sub60_sql::typing::#with_columns::<
                        _,
                        #count,
                    >(#table_binding);
                });
                sql.insert_rows.push(binding);
            }
        }
    }

    for comparison in &inference.comparisons {
        let Term::Position { index, location, .. } = &comparison.left else {
            continue;
        };
        if let Some(lookup) = sql.term_type(&comparison.left, &schema) {
            let binding = Ident::new(
                &format!("position_{}", sql.positions.len()),
                Span::mixed_site(),
            );
            checks.push(quote!(let #binding = #lookup;));
            sql.positions.insert((*index, *location), binding);
        }
    }

    // Each arithmetic operation is bound once because an operation used twice
    // would report its errors twice. The inner operations come first in the
    // list. An outer operation's type can then reuse their bindings.
    for operation in &inference.operations {
        let Term::Arithmetic { span: key, .. } = operation else { continue };
        if let Some(ty) = sql.term_type(operation, &schema) {
            let binding = Ident::new(
                &format!("operation_{}", sql.operations.len()),
                Span::mixed_site(),
            );
            checks.push(quote!(let #binding = #ty;));
            sql.operations.insert(*key, binding);
        }
    }

    for comparison in &inference.comparisons {
        if let (Some(left), Some(right)) = (
            sql.term_type(&comparison.left, &schema),
            sql.term_type(&comparison.right, &schema),
        ) {
            let compare = call_at(
                "compare",
                &left,
                &right,
                sql.span_at(comparison.location),
            );
            checks.push(quote!(#compare;));
        }
    }

    let mut bind_types = Vec::new();

    for (index, bind) in sql.binds.iter().enumerate() {
        if let BindKind::Query | BindKind::Projection(_) = bind.kind {
            bind_types.push(None);
            continue;
        }
        match sql.bind_type(index, inference.binds.get(&index), &schema) {
            Some(ty) => bind_types.push(Some(ty)),
            None => errors.push(syn::Error::new(
                bind.span,
                "can't infer the type of this bind. Write its type or its \
                 column after a colon, like `{id: i64}` or `{id: users.id}`",
            )),
        }
    }

    if let Some(outputs) = &inference.outputs
        && let Err(error) = sql.alias_repeated_outputs(outputs)
    {
        errors.push(error);
    }

    let with_columns = match inference.outputs {
        Some(outputs) => match sql.columns(outputs, &schema) {
            Ok(columns) => Some(quote!(.with_columns(#columns))),
            Err(error) => {
                errors.push(error);
                None
            },
        },
        None => {
            if let Some(annotation) = sql.output_annotations.first() {
                errors.push(syn::Error::new(
                    annotation.span,
                    "this statement has no output columns to annotate",
                ));
            }
            None
        },
    };

    if let Some(error) = errors.into_iter().reduce(|mut all, error| {
        all.combine(error);
        all
    }) {
        return Err(error);
    }

    let read_only = inference.reads_only.then(|| quote!(.read_only()));

    let Sql { fragments, binds, .. } = sql;

    let params = binds
        .into_iter()
        .zip(bind_types)
        .enumerate()
        .map(|(index, (bind, ty))| match ty {
            Some(ty) => bind.into_param(index, &ty),
            None => {
                let (fragment, _) = bindings(index);
                quote!(#fragment)
            },
        })
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .fold(quote!(()), |rest, param| quote!((#param, #rest)));

    Ok(quote! {
        {
            let #schema = ::core::marker::PhantomData;
            #(#values)*
            #(#checks)*
            ::sub60_sql::typing::in_schema(
                #schema,
                ::sub60_sql::Statement::new(&[#(#fragments),*], #params),
            )
            #with_columns
            #read_only
        }
    })
}

/// Returns the identifier named `name`, raw if `name` is a Rust keyword, or
/// `None` if no identifier has that name.
pub(crate) fn identifier(name: &str, span: Span) -> Option<Ident> {
    if is_ident(name) {
        Some(Ident::new(name, span))
    } else if is_ident(&format!("r#{name}")) {
        Some(Ident::new_raw(name, span))
    } else {
        None
    }
}

/// Spells a name as a tuple type with one `Char` per character.
pub(crate) fn name_type(name: &Ident) -> TokenStream {
    let chars = name
        .unraw()
        .to_string()
        .chars()
        .map(Literal::character)
        .collect::<Vec<_>>();
    quote! { (#(::sub60_sql::typing::Char<#chars>,)*) }
}

fn is_ident(name: &str) -> bool {
    syn::parse_str::<Ident>(name).is_ok()
}

/// Calls the function of `sub60_sql::typing` named `function` on the types
/// `left` and `right` from `span`.
fn call_at(
    function: &str,
    left: &TokenStream,
    right: &TokenStream,
    span: Span,
) -> TokenStream {
    // Every token of the call is at `span` because rustc reports a failed
    // bound on the whole call, otherwise errors would span the whole macro
    // call.
    let span = Span::mixed_site().located_at(span);
    let function = Ident::new(function, span);
    let [left_binding, right_binding] =
        ["left", "right"].map(|name| Ident::new(name, span));
    quote_spanned! {span=>
        {
            let #left_binding = #left;
            let #right_binding = #right;
            ::sub60_sql::typing::#function(#left_binding, #right_binding)
        }
    }
}

/// Looks up the type of a table in the statement's schema.
fn table_type(table: &Ident, span: Span, schema: &Ident) -> TokenStream {
    let name = table.unraw();
    let message = format!("`{{Self}}` has no table `{name}`");
    let chars = name_type(table);
    // Every token of the lookup shares one span. Rustc reports a missing name
    // through two obligations, and it merges their errors only when their
    // spans are equal.
    let span = Span::mixed_site().located_at(span);
    // The traits are named after the names they look up because rustc points
    // out "similarly named" traits that a failing type does implement.
    let table_trait = Ident::new(&format!("table_{name}"), span);
    let table_of = Ident::new("table_of", span);
    // Each lookup declares local traits with the names written into their
    // error messages. Rustc would qualify the names if errors printed them as
    // types (e.g. `f::lower`) because other queries declare types with the
    // same names.
    quote_spanned! {span=>
        {
            #[allow(non_camel_case_types)]
            #[diagnostic::on_unimplemented(
                message = #message,
                label = "this table isn't in the schema"
            )]
            trait #table_trait {
                type Table;

                fn #table_of(
                    _: ::core::marker::PhantomData<Self>,
                ) -> ::core::marker::PhantomData<Self::Table> {
                    ::core::marker::PhantomData
                }
            }

            #[diagnostic::do_not_recommend]
            impl<S: ::sub60_sql::typing::HasTable<#chars>> #table_trait for S {
                type Table = S::Table;
            }

            <_ as #table_trait>::#table_of(#schema)
        }
    }
}

/// Looks up the type of `table.column` in the statement's schema, and checks
/// that statements can write the column if `writes` is true.
#[expect(clippy::too_many_arguments)]
fn column_type(
    table: &Ident,
    column: &Ident,
    span: Span,
    schema: &Ident,
    writes: bool,
) -> TokenStream {
    let table = table_type(table, span, schema);
    let name = column.unraw();
    let column_message = format!("`{{Self}}` has no column `{name}`");
    let column_chars = name_type(column);
    // The lookup's span and its trait's name are picked for the same reasons
    // as in `table_type`.
    let span = Span::mixed_site().located_at(span);
    let column_trait = Ident::new(&format!("column_{name}"), span);
    let column_of = Ident::new("column_of", span);
    let access_of = Ident::new("access_of", span);
    let table_binding = Ident::new("table", span);
    // The check reads the access through the lookup's trait because a missing
    // column then turns the access into an error type, and rustc doesn't report
    // a missing column twice.
    let writable = writes.then(|| {
        let message = format!("the column `{name}` is read-only");
        let writable_trait = Ident::new(&format!("writable_{name}"), span);
        let writable = Ident::new("writable", span);
        quote_spanned! {span=>
            #[allow(non_camel_case_types)]
            #[diagnostic::on_unimplemented(
                message = #message,
                label = "statements can't write this column"
            )]
            trait #writable_trait {}

            impl #writable_trait for ::sub60_sql::typing::ReadWrite {}

            fn #writable<A: #writable_trait>(_: ::core::marker::PhantomData<A>) {}

            #writable(<_ as #column_trait>::#access_of(#table_binding));
        }
    });
    quote_spanned! {span=>
        {
            #[allow(non_camel_case_types)]
            #[diagnostic::on_unimplemented(
                message = #column_message,
                label = "this column isn't in the table"
            )]
            trait #column_trait {
                type Type: ?Sized;
                type Access;

                fn #column_of(
                    _: ::core::marker::PhantomData<Self>,
                ) -> ::core::marker::PhantomData<Self::Type> {
                    ::core::marker::PhantomData
                }

                fn #access_of(
                    _: ::core::marker::PhantomData<Self>,
                ) -> ::core::marker::PhantomData<Self::Access> {
                    ::core::marker::PhantomData
                }
            }

            #[diagnostic::do_not_recommend]
            impl<T: ::sub60_sql::typing::HasColumn<#column_chars> + ?Sized>
                #column_trait for T
            {
                type Type = T::Type;
                type Access = T::Access;
            }

            let #table_binding = #table;

            #writable

            <_ as #column_trait>::#column_of(#table_binding)
        }
    }
}

/// Checks that the statement's schema has no table named `name`.
fn no_table_named(name: &Ident, span: Span, schema: &Ident) -> TokenStream {
    let chars = name_type(name);
    let span = Span::mixed_site().located_at(span);
    // The trait is named after the CTE because rustc's error names the trait.
    let check_trait =
        Ident::new(&format!("cte_{}_shadows_a_table", name.unraw()), span);
    let check = Ident::new("check", span);
    // We check that the table is missing through an ambiguity because Rust
    // can't require that a type doesn't implement a trait. The trait below has
    // an impl for every schema and a second impl for schemas with the table.
    // For a schema with the table, rustc can't tell which impl the call means
    // and reports the ambiguity.
    quote_spanned! {span=>
        {
            #[allow(non_camel_case_types)]
            trait #check_trait<A> {
                fn #check(_: ::core::marker::PhantomData<Self>) {}
            }

            impl<S> #check_trait<()> for S {}

            impl<S: ::sub60_sql::typing::HasTable<#chars>> #check_trait<u8> for S {}

            <_ as #check_trait<_>>::#check(#schema);
        }
    }
}

/// Returns the name of the binding that holds the type of the column at `index`
/// of the query bound at `bind`.
fn bound_column_binding(bind: usize, index: usize) -> Ident {
    Ident::new(&format!("query_{bind}_column_{index}"), Span::mixed_site())
}

/// Returns the name of the binding that holds the value of the bind at `bind`.
fn value_binding(bind: usize) -> Ident {
    Ident::new(&format!("value_{bind}"), Span::mixed_site())
}

/// Returns the variable names for the SQL fragment and its columns.
fn bindings(bind: usize) -> (Ident, Ident) {
    (
        Ident::new(&format!("fragment_{bind}"), Span::mixed_site()),
        Ident::new(&format!("columns_{bind}"), Span::mixed_site()),
    )
}

/// Looks up the type that a function of the statement's dialect returns for
/// the arguments in `args`.
fn function_type(
    function: &Ident,
    args: &TokenStream,
    span: Span,
    schema: &Ident,
) -> TokenStream {
    let name = function.unraw();
    let message = format!(
        "`{{Self}}` has no function `{name}` that takes these arguments"
    );
    let chars = name_type(function);
    // The span and the trait's name are picked for the same reasons as in
    // `column_type`.
    let span = Span::mixed_site().located_at(span);
    let function_trait = Ident::new(&format!("function_{name}"), span);
    let call = Ident::new("call", span);
    quote_spanned! {span=>
        {
            #[allow(non_camel_case_types)]
            #[diagnostic::on_unimplemented(
                message = #message,
                label = "this function isn't in the dialect"
            )]
            trait #function_trait<A> {
                type Output: ?Sized;

                fn #call(
                    _: ::core::marker::PhantomData<Self>,
                    _: A,
                ) -> ::core::marker::PhantomData<Self::Output> {
                    ::core::marker::PhantomData
                }
            }

            #[diagnostic::do_not_recommend]
            impl<D: ::sub60_sql::typing::HasFunction<#chars, A>, A>
                #function_trait<A> for D
            {
                type Output = D::Output;
            }

            <_ as #function_trait<_>>::#call(
                ::sub60_sql::typing::dialect_of(#schema),
                #args,
            )
        }
    }
}

struct Sql {
    fragments: Vec<String>,
    /// The offset in `text` where each fragment starts.
    fragment_offsets: Vec<usize>,
    binds: Vec<Bind>,
    output_annotations: Vec<OutputAnnotation>,
    /// The bindings that hold the types of the columns the statement looks
    /// up, keyed by their table, column and location in `text`.
    lookups: HashMap<(String, String, Location), Ident>,
    /// The bindings that hold the types of the columns that an `INSERT`
    /// without a column list fills, keyed by their position and the location
    /// of their value in `text`.
    positions: HashMap<(usize, Location), Ident>,
    /// The bindings that hold the type of the table that an `INSERT` without
    /// a column list fills, one per row of values.
    insert_rows: Vec<Ident>,
    /// The bindings that hold the types of the statement's arithmetic
    /// operations, keyed by their span in `text`.
    operations: HashMap<sqlparser::tokenizer::Span, Ident>,
    /// The whole statement. Its binds are replaced by `?1`, `?2`, and so on.
    text: String,
    /// The offset in `text` and the span of each token.
    pieces: Vec<(usize, Span)>,
    /// Whether no token has been pushed yet.
    is_empty: bool,
    /// Whether the next token follows the last one without a space.
    glue_next: bool,
}
/// A value bound to a statement.
struct Bind {
    expr: Expr,
    kind: BindKind,
    annotation: Option<TypeAnnotation>,
    /// The span of the braces around the bind.
    span: Span,
}

/// The part of a statement that a bind fills.
enum BindKind {
    /// A parameter that takes the bind's value.
    Single,
    /// One parameter per item of the bind's list.
    List,
    /// A group of columns in the SELECT list.
    Projection(Aliases),
    /// A query whose SQL takes the place of a CTE's body.
    Query,
}

/// The type an output column is read into, written as `{: T}` after the
/// column.
struct OutputAnnotation {
    ty: Type,
    /// The offset in `text` where the annotation appeared.
    offset: usize,
    /// The span of the braces around the annotation.
    span: Span,
}

/// The type a bound value is annotated with.
enum TypeAnnotation {
    /// A column written as `table.column`.
    Column(Ident, Ident),
    /// A Rust type.
    Type(Type),
}

enum Aliases {
    Table(Ident),
    Tuple(Vec<Self>),
}

impl Aliases {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        if !input.peek(syn::token::Paren) {
            return Ok(Self::Table(input.call(Ident::parse_any)?));
        }

        let content;
        syn::parenthesized!(content in input);
        let aliases = content.parse_terminated(Self::parse, Token![,])?;
        if aliases.is_empty() {
            return Err(content.error("expected a table alias"));
        }

        Ok(Self::Tuple(aliases.into_iter().collect()))
    }

    fn resolve(
        &self,
        inference: &infer::Inference,
        schema: &Ident,
        names: &mut Vec<String>,
    ) -> syn::Result<TokenStream> {
        match self {
            Self::Table(alias) => {
                let name = alias.unraw().to_string();
                let span = alias.span();
                let (table, nullable) = inference
                    .projection_source(&name)
                    .map_err(|message| syn::Error::new(span, message))?;
                let table = identifier(table, span).ok_or_else(|| {
                    syn::Error::new(span, "invalid table name")
                })?;
                let table = table_type(&table, span, schema);

                names.push(name);
                if nullable {
                    Ok(quote!(::sub60_sql::typing::nullable_table(#table)))
                } else {
                    Ok(table)
                }
            },
            Self::Tuple(aliases) => {
                let tables = aliases
                    .iter()
                    .map(|alias| alias.resolve(inference, schema, names))
                    .collect::<syn::Result<Vec<_>>>()?;

                Ok(quote!((#(#tables,)*)))
            },
        }
    }
}

impl Bind {
    fn evaluate(
        &self,
        index: usize,
        inference: &infer::Inference,
        schema: &Ident,
    ) -> syn::Result<TokenStream> {
        let span = Span::mixed_site().located_at(self.span);
        let expr = &self.expr;

        Ok(match &self.kind {
            BindKind::Single | BindKind::List => {
                let value = value_binding(index);
                quote_spanned! {span=> let #value = #expr;}
            },
            BindKind::Query => {
                let (statement, columns) = bindings(index);
                let split_query = Ident::new("split_query", span);
                quote_spanned! {span=>
                    let (#statement, #columns) =
                        ::sub60_sql::typing::#split_query(#schema, #expr);
                }
            },
            BindKind::Projection(aliases) => {
                if !inference.projection_slots.contains(&index) {
                    return Err(syn::Error::new(
                        self.span,
                        "a projection must be a whole item of the outer SELECT",
                    ));
                }

                let mut names = Vec::new();
                let sources = aliases.resolve(inference, schema, &mut names)?;
                let (param, row) = bindings(index);
                quote_spanned! {span=>
                    let (#param, #row) = ::sub60_sql::typing::project(
                        #sources, &[#(#names),*], #index, #expr,
                    );
                }
            },
        })
    }

    /// Turns the bind into the expression of its statement parameter. The value
    /// has to encode like the type in the `PhantomData` that `ty` builds.
    fn into_param(self, index: usize, ty: &TokenStream) -> TokenStream {
        let Self { kind, span, .. } = self;

        // The expansion around the bound expression is at the bind with the
        // hygiene of `call_at`'s tokens. Rustc reports a failed bound over the
        // receiver and the arguments of the call, and their span covers the
        // whole macro call when their hygiene differs.
        let span = Span::mixed_site().located_at(span);
        let expected = Ident::new("expected", span);
        let mut value = value_binding(index);
        value.set_span(span);

        if let BindKind::List = kind {
            quote_spanned! {span=>
                {
                    let #expected = #ty;
                    ::core::iter::Iterator::collect::<::sub60_sql::params::List<_>>(
                        ::core::iter::Iterator::inspect(
                            ::core::iter::IntoIterator::into_iter(#value),
                            |item| {
                                use ::sub60_sql::typing::CheckType as _;
                                item.check_type(#expected);
                            },
                        ),
                    )
                }
            }
        } else {
            quote_spanned! {span=>
                {
                    let #expected = #ty;
                    {
                        use ::sub60_sql::typing::CheckType as _;
                        #value.check_type(#expected);
                    }
                    ::sub60_sql::params::Single(#value)
                }
            }
        }
    }

    fn parse(group: &Group) -> syn::Result<Self> {
        let span = group.span();

        let parser = |input: ParseStream<'_>| {
            if input.peek2(Token![=>]) {
                let aliases = Aliases::parse(input)?;
                input.parse::<Token![=>]>()?;
                return Ok(Self {
                    expr: input.parse()?,
                    kind: BindKind::Projection(aliases),
                    annotation: None,
                    span,
                });
            }

            let kind = if input.peek(Token![..]) {
                input.parse::<Token![..]>()?;
                BindKind::List
            } else {
                BindKind::Single
            };

            let expr = input.parse::<Expr>()?;
            let annotation = if input.is_empty() {
                None
            } else {
                input.parse::<Token![:]>()?;
                if input.peek(syn::Ident) && input.peek2(Token![.]) {
                    let table = input.parse::<Ident>()?;
                    input.parse::<Token![.]>()?;
                    let column = input.parse::<Ident>()?;
                    Some(TypeAnnotation::Column(table, column))
                } else {
                    Some(TypeAnnotation::Type(input.parse()?))
                }
            };

            Ok(Self { expr, kind, annotation, span })
        };

        parser.parse2(group.stream()).map_err(|error| {
            syn::Error::new(
                span,
                format!("expected an expression to bind: {error}"),
            )
        })
    }
}

impl Sql {
    /// Adds an alias to each output column that would otherwise have the same
    /// name as another one.
    ///
    /// Returns an error if the statement itself gives two columns the same
    /// alias.
    fn alias_repeated_outputs(
        &mut self,
        outputs: &[Output],
    ) -> syn::Result<()> {
        // Repeated names are valid SQL. We only alias them to get around a
        // limitation of D1, whose batches return rows as objects keyed by
        // column name. Otherwise columns with the same name would overwrite
        // each other.
        //
        // TODO: remove these aliases once the d1_binding_jsrpc flag is
        // stabilized.
        let mut names = HashSet::new();

        for output in outputs.iter().filter(|output| output.is_aliased) {
            let name = output.name.as_deref().unwrap_or_default();
            if !names.insert(name.to_ascii_lowercase()) {
                return Err(syn::Error::new(
                    self.span_at(output.span.start),
                    format!("another column already has the alias `{name}`"),
                ));
            }
        }

        let mut aliases = Vec::new();

        for (index, output) in outputs.iter().enumerate() {
            let is_projection = matches!(
                output.term,
                Term::Bind(bind) if matches!(
                    self.binds[bind].kind,
                    BindKind::Projection(_),
                ),
            );

            if output.is_aliased
                || is_projection
                || matches!(output.term, Term::Wildcard)
            {
                continue;
            }

            let start = self.offset_at(output.span.start);
            let end = self.output_end(start);

            // SQLite names an expression after its SQL.
            let name = output
                .name
                .as_deref()
                .unwrap_or(&self.text[start..end])
                .to_ascii_lowercase();

            // SQLite names a rowid after the table's `INTEGER PRIMARY KEY`. We
            // always alias it because the macro doesn't know that column's
            // name.
            let is_rowid = matches!(name.as_str(), "rowid" | "oid" | "_rowid_");

            if (is_rowid && outputs.len() > 1) || !names.insert(name) {
                aliases.push((index, end));
            }
        }

        // The last alias goes in first because each one moves the text after
        // it.
        for (index, end) in aliases.into_iter().rev() {
            let fragment =
                self.fragment_offsets.partition_point(|offset| *offset <= end)
                    - 1;
            self.fragments[fragment].insert_str(
                end - self.fragment_offsets[fragment],
                &format!(r#" AS "c.{index}""#),
            );
        }

        Ok(())
    }

    /// Refers to a binding of the expansion from the token at `location`.
    fn binding_at(&self, binding: &Ident, location: Location) -> TokenStream {
        // The binding is named with the token's location because errors about
        // its type would otherwise span the whole macro call.
        let span = Span::mixed_site().located_at(self.span_at(location));
        let binding = Ident::new(&binding.to_string(), span);
        quote!(#binding)
    }

    /// Returns the type that the value of the bind at `index` has to encode
    /// like, or `None` if the macro can't infer it. An annotation takes
    /// precedence over the `inferred` term.
    fn bind_type(
        &self,
        index: usize,
        inferred: Option<&Term>,
        schema: &Ident,
    ) -> Option<TokenStream> {
        let bind = &self.binds[index];
        match &bind.annotation {
            Some(TypeAnnotation::Type(ty)) => {
                Some(quote!(::core::marker::PhantomData::<#ty>))
            },
            Some(TypeAnnotation::Column(table, column)) => {
                Some(column_type(table, column, bind.span, schema, false))
            },
            None => self.term_type(inferred?, schema),
        }
    }

    /// Returns the bind in a group of tokens if the group is the body of a CTE
    /// and holds nothing but the bind.
    fn bound_query_in(&self, group: &Group) -> Option<Group> {
        if group.delimiter() != Delimiter::Parenthesis {
            return None;
        }

        // A CTE's body comes after `AS`, or after `MATERIALIZED` when the CTE
        // has a hint. No other part of SQL puts parentheses after either word.
        let last_word = self
            .text
            .trim_end()
            .rsplit(|char: char| !char.is_alphanumeric() && char != '_')
            .next()?;
        if !["AS", "MATERIALIZED"]
            .iter()
            .any(|word| last_word.eq_ignore_ascii_case(word))
        {
            return None;
        }

        let mut tokens = group.stream().into_iter();
        match (tokens.next(), tokens.next()) {
            (Some(TokenTree::Group(bind)), None)
                if bind.delimiter() == Delimiter::Brace =>
            {
                Some(bind)
            },
            _ => None,
        }
    }

    /// Builds the list of the types of the statement's output columns.
    #[expect(clippy::too_many_lines)]
    fn columns(
        &self,
        outputs: Vec<Output>,
        schema: &Ident,
    ) -> syn::Result<TokenStream> {
        let mut errors = Vec::new();

        // An annotation belongs to the last output that starts before it. The
        // annotation is misplaced if a comma or a clause outside of
        // parentheses comes between the two.
        let mut annotations: Vec<Option<&OutputAnnotation>> =
            outputs.iter().map(|_| None).collect();
        for annotation in &self.output_annotations {
            let target = outputs
                .iter()
                .map(|output| self.offset_at(output.span.start))
                .enumerate()
                .filter(|(_, start)| *start <= annotation.offset)
                .max_by_key(|(_, start)| *start)
                .filter(|(_, start)| {
                    annotation.offset <= self.output_end(*start)
                });
            match target {
                Some((index, _)) if annotations[index].is_none() => {
                    annotations[index] = Some(annotation);
                },
                _ => errors.push(syn::Error::new(
                    annotation.span,
                    "an output annotation goes right after a column of the \
                     `SELECT` or `RETURNING` list",
                )),
            }
        }

        let mut decoders = Vec::new();

        for (output, annotation) in outputs.into_iter().zip(annotations) {
            let span = self.span_at(output.span.start);
            if let Term::Wildcard = output.term {
                errors.push(syn::Error::new(
                    span,
                    "list the columns instead of using `*`",
                ));
                continue;
            }

            if let Term::Bind(index) = output.term
                && let Some(Bind { kind: BindKind::Projection(_), .. }) =
                    self.binds.get(index)
            {
                if let Some(annotation) = annotation {
                    return Err(syn::Error::new(
                        annotation.span,
                        "use .read_as() on the projected column",
                    ));
                }
                let (_, row) = bindings(index);
                decoders.push(quote!(#row));
                continue;
            }

            let inferred = self.term_type(&output.term, schema);

            let column = match (inferred, annotation) {
                (Some(column), None) => {
                    quote!(::sub60_sql::typing::owned_of(#column))
                },
                (Some(column), Some(annotation)) => {
                    let ty = &annotation.ty;
                    quote_spanned! {annotation.span=>
                        ::sub60_sql::typing::read_as::<#ty, _>(#column)
                    }
                },
                (None, Some(annotation)) => {
                    let ty = &annotation.ty;
                    quote!(::sub60_sql::typing::scalar::<#ty>())
                },
                (None, None) => {
                    errors.push(syn::Error::new(
                        span,
                        "can't infer the type of this column. Write its type \
                         after it, like `{: i64}`",
                    ));
                    continue;
                },
            };
            decoders.push(column);
        }

        match errors.into_iter().reduce(|mut all, error| {
            all.combine(error);
            all
        }) {
            Some(errors) => Err(errors),
            None => Ok(match decoders.as_slice() {
                [] => quote!(::sub60_sql::Execute),
                [one] => one.clone(),
                _ => quote!((#(#decoders,)*)),
            }),
        }
    }

    fn current(&mut self) -> &mut String {
        self.fragments.last_mut().expect("there's always a fragment")
    }

    /// Returns the byte offset of a location in `text`.
    fn offset_at(&self, location: Location) -> usize {
        // The parser counts lines and columns of characters from 1.
        let mut current = (1, 1);
        for (index, char) in self.text.char_indices() {
            if current == (location.line, location.column) {
                return index;
            }
            current = if char == '\n' {
                (current.0 + 1, 1)
            } else {
                (current.0, current.1 + 1)
            };
        }
        self.text.len()
    }

    /// Returns the offset in `text` where the output column containing the
    /// offset `start` ends.
    fn output_end(&self, start: usize) -> usize {
        const CLAUSES: [&str; 9] = [
            "EXCEPT",
            "FROM",
            "GROUP",
            "HAVING",
            "INTERSECT",
            "LIMIT",
            "ORDER",
            "UNION",
            "WHERE",
        ];

        let mut depth = 0_usize;
        let mut previous = "";

        // The depth is counted from the start of the statement because the span
        // of a subquery starts inside its parentheses.
        for (offset, _) in &self.pieces {
            let rest = &self.text[*offset..];
            let word = rest
                .split(|char: char| !char.is_alphanumeric() && char != '_')
                .next()
                .unwrap_or_default();

            if rest.starts_with(['(', '[']) {
                depth += 1;
            } else if rest.starts_with([')', ']']) {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && *offset > start {
                // The `FROM` of an `IS DISTINCT FROM` doesn't start a clause.
                let is_operator = word.eq_ignore_ascii_case("FROM")
                    && previous.eq_ignore_ascii_case("DISTINCT");

                let is_clause = CLAUSES
                    .iter()
                    .any(|clause| word.eq_ignore_ascii_case(clause));

                if rest.starts_with([',', ';']) || is_clause && !is_operator {
                    return self.text[..*offset].trim_end().len();
                }
            }

            previous = word;
        }

        self.text.trim_end().len()
    }

    /// Turns a parse error into a compile error at the token where parsing
    /// stopped.
    fn parse_error(&self, error: &ParserError) -> syn::Error {
        let error = error.to_string();
        let error = error.strip_prefix("sql parser error: ").unwrap_or(&error);

        // Errors at the end of the statement have no location.
        let Some((message, location)) = error.rsplit_once(" at Line: ") else {
            let span = self
                .pieces
                .last()
                .map_or_else(Span::call_site, |(_, span)| *span);
            return syn::Error::new(span, error);
        };

        let span = location
            .split_once(", Column: ")
            .and_then(|(line, column)| {
                Some(Location {
                    line: line.parse().ok()?,
                    column: column.parse().ok()?,
                })
            })
            .map_or_else(Span::call_site, |location| self.span_at(location));

        syn::Error::new(span, message)
    }

    /// Pushes a bind whose query becomes the body of a CTE.
    fn push_bound_query(&mut self, group: &Group) -> syn::Result<()> {
        let expr = syn::parse2::<Expr>(group.stream()).map_err(|error| {
            syn::Error::new(
                group.span(),
                format!(
                    "expected a statement to bind as the CTE's body: {error}"
                ),
            )
        })?;

        self.pieces.push((self.text.len(), group.span()));
        self.text.push_str(&infer::body_query(self.binds.len()));
        self.binds.push(Bind {
            expr,
            kind: BindKind::Query,
            annotation: None,
            span: group.span(),
        });
        self.fragments.push(String::new());
        self.fragment_offsets.push(self.text.len());
        self.is_empty = false;
        self.glue_next = false;

        Ok(())
    }

    fn push_group(&mut self, group: &Group) -> syn::Result<()> {
        let (open, close, glue_open) = match group.delimiter() {
            Delimiter::Brace => return self.push_hole(group),
            // TODO: Square brackets quote identifiers in SQLite, but not in
            // every dialect.
            Delimiter::Bracket => ("[", "]", false),
            Delimiter::Parenthesis => ("(", ")", true),
            Delimiter::None => return self.push_tokens(group.stream()),
        };

        let bound_query = self.bound_query_in(group);

        self.push_text(open, group.span_open(), glue_open, true);
        match bound_query {
            Some(bound_query) => self.push_bound_query(&bound_query)?,
            None => self.push_tokens(group.stream())?,
        }
        self.push_text(close, group.span_close(), true, false);

        Ok(())
    }

    fn push_hole(&mut self, group: &Group) -> syn::Result<()> {
        let mut tokens = group.stream().into_iter().peekable();

        // A lone `:` starts an output annotation. A `::` starts the path of
        // an expression to bind instead.
        if let Some(TokenTree::Punct(colon)) = tokens.peek()
            && colon.as_char() == ':'
            && colon.spacing() == Spacing::Alone
        {
            let parser = |input: ParseStream<'_>| {
                input.parse::<Token![:]>()?;
                input.parse::<Type>()
            };
            self.output_annotations.push(OutputAnnotation {
                ty: parser.parse2(group.stream())?,
                offset: self.text.len(),
                span: group.span(),
            });
            return Ok(());
        }

        let bind = Bind::parse(group)?;

        if !self.is_empty && !self.glue_next {
            self.current().push(' ');
            self.text.push(' ');
        }

        self.pieces.push((self.text.len(), group.span()));
        self.text.push_str(&format!("?{}", self.binds.len() + 1));
        self.binds.push(bind);
        self.fragments.push(String::new());
        self.fragment_offsets.push(self.text.len());
        self.is_empty = false;
        self.glue_next = false;

        Ok(())
    }

    fn push_literal(&mut self, literal: Literal) -> syn::Result<()> {
        let span = literal.span();

        let text = match Lit::new(literal) {
            Lit::Str(string) => {
                format!("'{}'", string.value().replace('\'', "''"))
            },
            Lit::Int(int) if int.suffix().is_empty() => {
                int.base10_digits().to_owned()
            },
            Lit::Float(float) if float.suffix().is_empty() => {
                float.base10_digits().to_owned()
            },
            Lit::Char(char) => {
                return Err(syn::Error::new(
                    char.span(),
                    "SQL strings are written with double quotes",
                ));
            },
            other => {
                return Err(syn::Error::new(
                    other.span(),
                    "SQL has no literals of this kind",
                ));
            },
        };

        self.push_text(&text, span, false, false);

        Ok(())
    }

    #[expect(clippy::too_many_arguments)]
    fn push_text(
        &mut self,
        text: &str,
        span: Span,
        glue_previous: bool,
        glue_next: bool,
    ) {
        if !self.is_empty && !self.glue_next && !glue_previous {
            self.current().push(' ');
            self.text.push(' ');
        }

        self.current().push_str(text);
        self.pieces.push((self.text.len(), span));
        self.text.push_str(text);
        self.is_empty = false;
        self.glue_next = glue_next;
    }

    fn push_tokens(&mut self, tokens: TokenStream) -> syn::Result<()> {
        for token in tokens {
            match token {
                TokenTree::Group(group) => self.push_group(&group)?,
                TokenTree::Ident(ident) => {
                    self.push_text(
                        &ident.to_string(),
                        ident.span(),
                        false,
                        false,
                    );
                },
                TokenTree::Literal(literal) => self.push_literal(literal)?,
                TokenTree::Punct(punct) => {
                    let char = punct.as_char();
                    self.push_text(
                        char.encode_utf8(&mut [0; 4]),
                        punct.span(),
                        matches!(char, ',' | '.' | ';'),
                        char == '.' || punct.spacing() == Spacing::Joint,
                    );
                },
            }
        }

        Ok(())
    }

    /// Returns the span of the token at a location in `text`.
    fn span_at(&self, location: Location) -> Span {
        let offset = self.offset_at(location);

        self.pieces
            .iter()
            .rev()
            .find(|(start, _)| *start <= offset)
            .map_or_else(Span::call_site, |(_, span)| *span)
    }

    /// Returns the type of a term, or `None` if the macro can't infer it.
    #[expect(clippy::too_many_lines)]
    fn term_type(&self, term: &Term, schema: &Ident) -> Option<TokenStream> {
        match term {
            Term::Column(column) => {
                if let Some(binding) = self.lookups.get(&(
                    column.table.clone(),
                    column.column.clone(),
                    column.location,
                )) {
                    return Some(self.binding_at(binding, column.location));
                }
                let span = self.span_at(column.location);
                Some(column_type(
                    &identifier(&column.table, span)?,
                    &identifier(&column.column, span)?,
                    span,
                    schema,
                    false,
                ))
            },
            Term::Position { row, index, location } => {
                if let Some(binding) = self.positions.get(&(*index, *location))
                {
                    return Some(self.binding_at(binding, *location));
                }
                let table = self.insert_rows.get(*row)?;
                let span =
                    Span::mixed_site().located_at(self.span_at(*location));
                let column_at = Ident::new("column_at", span);
                let index = Literal::usize_unsuffixed(*index);
                Some(quote_spanned! {span=>
                    ::sub60_sql::typing::#column_at::<_, #index>(#table)
                })
            },
            Term::BoundColumn { bind, index, location } => {
                let column = bound_column_binding(*bind, *index);
                Some(self.binding_at(&column, *location))
            },
            Term::Bind(index) => self.bind_type(*index, None, schema),
            Term::Primitive(primitive) => {
                let ty = match primitive {
                    Primitive::Integer => quote!(i64),
                    Primitive::Real => quote!(f64),
                    Primitive::Text => quote!(str),
                    Primitive::Blob => quote!([u8]),
                    Primitive::Boolean => quote!(bool),
                };
                Some(quote!(::core::marker::PhantomData::<#ty>))
            },
            Term::Cast { term, to } => {
                let term = self.term_type(term, schema)?;
                let to = match to {
                    Primitive::Integer => quote!(i64),
                    Primitive::Real => quote!(f64),
                    Primitive::Text => quote!(&'static str),
                    Primitive::Blob => quote!(&'static [u8]),
                    Primitive::Boolean => quote!(bool),
                };
                Some(quote!(::sub60_sql::typing::cast_to::<#to, _>(#term)))
            },
            Term::Condition(left, right) => {
                let left = self.term_type(left, schema)?;
                let right = self.term_type(right, schema)?;
                Some(quote!(::sub60_sql::typing::condition_of(#left, #right)))
            },
            Term::Arithmetic { left, right, divides, span } => {
                if let Some(binding) = self.operations.get(span) {
                    return Some(self.binding_at(binding, span.start));
                }
                let left = self.term_type(left, schema)?;
                let right = self.term_type(right, schema)?;
                let function =
                    if *divides { "quotient_of" } else { "arithmetic_of" };
                Some(call_at(function, &left, &right, self.span_at(span.start)))
            },
            Term::Concatenation(left, right) => {
                let left = self.term_type(left, schema)?;
                let right = self.term_type(right, schema)?;
                Some(quote!(
                    ::sub60_sql::typing::concatenation_of(#left, #right)
                ))
            },
            Term::Optional(term) => {
                let term = self.term_type(term, schema)?;
                Some(quote!(::sub60_sql::typing::optional_of(#term)))
            },
            Term::Case { branches, otherwise, location } => {
                let span = self.span_at(*location);
                let mut branches = branches.iter().rev();
                // Without an `ELSE`, the result is the last branch or NULL.
                let mut result = match otherwise {
                    Some(otherwise) => self.term_type(otherwise, schema)?,
                    None => {
                        let last = self.term_type(branches.next()?, schema)?;
                        quote!(::sub60_sql::typing::optional_of(#last))
                    },
                };
                for branch in branches {
                    let branch = self.term_type(branch, schema)?;
                    result = call_at("either_of", &branch, &result, span);
                }
                Some(result)
            },
            Term::Function { name, args, location } => {
                // SQL function names are case-insensitive, and dialects
                // declare them in lowercase.
                let name = name.to_lowercase();
                let span = self.span_at(*location);
                let function = identifier(&name, span)?;
                let mut list = quote!(::sub60_sql::typing::Nil);
                for arg in args.iter().rev() {
                    let arg = self.term_type(arg, schema)?;
                    list = quote!(::sub60_sql::typing::Cons(#arg, #list));
                }
                Some(function_type(&function, &list, span, schema))
            },
            Term::Union { left, right, location } => {
                if let Term::Null = **left {
                    let right = self.term_type(right, schema)?;
                    return Some(quote!(
                        ::sub60_sql::typing::optional_of(#right)
                    ));
                }
                let left = self.term_type(left, schema)?;
                if let Term::Null = **right {
                    return Some(quote!(
                        ::sub60_sql::typing::optional_of(#left)
                    ));
                }
                // A right side without a type leaves the column with the left
                // side's. A recursive CTE would otherwise never have a type
                // because its right side reads the CTE itself.
                match self.term_type(right, schema) {
                    Some(right) => Some(call_at(
                        "either_of",
                        &left,
                        &right,
                        self.span_at(*location),
                    )),
                    None => Some(left),
                }
            },
            Term::Null | Term::Wildcard | Term::Unknown => None,
        }
    }
}
