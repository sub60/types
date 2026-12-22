use proc_macro2::{Span, TokenStream};
use quote::quote;
use sqlparser::ast;
use sqlparser::dialect::SQLiteDialect;
use sqlparser::parser::Parser;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitStr, Token, Type, Visibility};

use crate::infer::{self, Primitive, Term};
use crate::sql::{identifier, name_type};

pub(crate) fn expand(input: TokenStream) -> syn::Result<TokenStream> {
    let View { visibility, name, schema, sql } = syn::parse2(input)?;

    let error = |message: &str| syn::Error::new(sql.span(), message);

    // TODO: don't hardcode SQLite, the dialect should pick the parser.
    let statements = Parser::parse_sql(&SQLiteDialect {}, &sql.value())
        .map_err(|error| syn::Error::new(sql.span(), error))?;

    let [ast::Statement::CreateView(view)] = statements.as_slice() else {
        return Err(error("expected a single `CREATE VIEW` statement"));
    };

    let inference = infer::infer_query(&view.query);

    if let Some((_, message)) = inference.errors.first() {
        return Err(error(message));
    }

    let outputs = inference.outputs.unwrap_or_default();

    let mut impls = Vec::new();

    for (index, output) in outputs.iter().enumerate() {
        // A list of names after the view's name renames its columns.
        let column = match view.columns.get(index) {
            Some(column) => Some(column.name.value.clone()),
            None => output.name.clone(),
        };
        let Some(column) = column else {
            return Err(error("every column of the view needs a name"));
        };
        let column = identifier(&column, sql.span())
            .ok_or_else(|| error("a column's name isn't a Rust identifier"))?;
        let ty = term_type(&output.term, &schema)
            .unwrap_or_else(|| quote!(::sub60_sql::Any));

        impls.push(crate::table::column(
            &visibility,
            &name,
            &column,
            &ty,
            true,
        ));
    }

    // The view has no positions, so positional `INSERT`s fail like other
    // writes.
    Ok(quote! {
        #[allow(non_camel_case_types)]
        #visibility enum #name {}

        impl ::sub60_sql::typing::Table for #name {}

        #(#impls)*
    })
}

/// Spells the type of a term, or returns `None` if the term has no type.
//
// The types are projections instead of the function calls that `sql!` uses
// because they have to be written in an impl.
#[expect(clippy::too_many_lines)]
fn term_type(term: &Term, schema: &Type) -> Option<TokenStream> {
    let sql =
        |ty: &TokenStream| quote!(<#ty as ::sub60_sql::Encode>::Sql<'static>);
    let column_sql = |ty: &TokenStream| {
        let sql = sql(ty);
        quote!(<#sql as ::sub60_sql::typing::ColumnSql>)
    };

    Some(match term {
        Term::Column(column) => {
            let span = Span::call_site();
            let table = name_type(&identifier(&column.table, span)?);
            let column = name_type(&identifier(&column.column, span)?);
            quote! {
                <<#schema as ::sub60_sql::typing::HasTable<#table>>::Table
                    as ::sub60_sql::typing::HasColumn<#column>>::Type
            }
        },
        Term::Primitive(primitive) => primitive_type(*primitive),
        Term::Optional(term) => {
            let term = column_sql(&term_type(term, schema)?);
            quote!(::core::option::Option<#term::NonNull>)
        },
        Term::Cast { term, to } => {
            let term = column_sql(&term_type(term, schema)?);
            let to = match to {
                Primitive::Text => quote!(&'static str),
                Primitive::Blob => quote!(&'static [u8]),
                primitive => primitive_type(*primitive),
            };
            quote!(#term::Like<#to>)
        },
        Term::Condition(left, right) => {
            let left = column_sql(&term_type(left, schema)?);
            let right = column_sql(&term_type(right, schema)?);
            quote!(#left::Like<#right::Like<bool>>)
        },
        Term::Concatenation(left, right) => {
            let left = column_sql(&term_type(left, schema)?);
            let right = column_sql(&term_type(right, schema)?);
            quote!(#left::Like<#right::Like<&'static str>>)
        },
        Term::Arithmetic { left, right, divides, .. } => {
            let left = column_sql(&term_type(left, schema)?);
            let right = column_sql(&term_type(right, schema)?);
            let output = quote! {
                <#left::NonNull
                    as ::sub60_sql::typing::Arithmetic<#right::NonNull>>::Output
            };
            // TODO: A division by zero is NULL in SQLite.
            if *divides {
                quote!(::core::option::Option<#output>)
            } else {
                quote!(#left::Like<#right::Like<#output>>)
            }
        },
        Term::Case { branches, otherwise, .. } => {
            let mut branches = branches.iter().rev();
            // Without an `ELSE`, the result is the last branch or NULL.
            let mut result = match otherwise {
                Some(otherwise) => term_type(otherwise, schema)?,
                None => {
                    let last =
                        column_sql(&term_type(branches.next()?, schema)?);
                    quote!(::core::option::Option<#last::NonNull>)
                },
            };
            for branch in branches {
                let branch = column_sql(&term_type(branch, schema)?);
                let rest = column_sql(&result);
                result = quote!(#branch::Like<#rest::Like<#branch::NonNull>>);
            }
            result
        },
        Term::Function { name, args, .. } => {
            let name = identifier(&name.to_lowercase(), Span::call_site())?;
            let name = name_type(&name);
            let mut list = quote!(::sub60_sql::typing::Nil);
            for arg in args.iter().rev() {
                let arg = term_type(arg, schema)?;
                list = quote!(::sub60_sql::typing::Cons<#arg, #list>);
            }
            quote! {
                <<#schema as ::sub60_sql::Schema>::Dialect
                    as ::sub60_sql::typing::HasFunction<#name, #list>>::Output
            }
        },
        Term::Union { left, right, .. } => {
            if let Term::Null = **left {
                let right = column_sql(&term_type(right, schema)?);
                return Some(quote!(::core::option::Option<#right::NonNull>));
            }
            let left_type = term_type(left, schema)?;
            let left = column_sql(&left_type);
            if let Term::Null = **right {
                return Some(quote!(::core::option::Option<#left::NonNull>));
            }
            // A right side without a type leaves the column with the left
            // side's, like in `sql!`.
            match term_type(right, schema) {
                Some(right) => {
                    let right = column_sql(&right);
                    quote!(#left::Like<#right::Like<#left::NonNull>>)
                },
                None => left_type,
            }
        },
        Term::Bind(_)
        | Term::Position { .. }
        | Term::BoundColumn { .. }
        | Term::Null
        | Term::Wildcard
        | Term::Unknown => return None,
    })
}

fn primitive_type(primitive: Primitive) -> TokenStream {
    match primitive {
        Primitive::Integer => quote!(i64),
        Primitive::Real => quote!(f64),
        Primitive::Text => quote!(str),
        Primitive::Blob => quote!([u8]),
        Primitive::Boolean => quote!(bool),
    }
}

struct View {
    visibility: Visibility,
    name: Ident,
    schema: Type,
    sql: LitStr,
}

impl Parse for View {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let visibility = input.parse()?;
        let name = input.parse()?;
        input.parse::<Token![for]>()?;
        let schema = input.parse()?;
        input.parse::<Token![=]>()?;
        let sql = input.parse()?;
        Ok(Self { visibility, name, schema, sql })
    }
}
