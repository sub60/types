mod infer;
mod sql;
mod table;
mod tables;
mod view;

use proc_macro::TokenStream;

/// Spells a name as a tuple type with one `Char` per character.
#[doc(hidden)]
#[proc_macro]
pub fn name(input: TokenStream) -> TokenStream {
    let name = syn::parse_macro_input!(input as syn::Ident);
    sql::name_type(&name).into()
}

/// Creates a `Statement` from SQL written as Rust tokens.
///
/// This macro lets you write a query as plain SQL in your Rust code, without
/// wrapping it in a string. To bind a Rust value as a parameter you wrap the
/// expression that computes it in braces:
///
/// ```ignore
/// sql!(SELECT name FROM users WHERE id = {user_id})
/// ```
///
/// Starting the braces with `..` binds each item of an iterator as its own
/// parameter. This can be used to pass lists:
///
/// ```ignore
/// sql!(SELECT name FROM users WHERE id IN ({..&ids}))
/// ```
///
/// Binding a `&str` where the query compares, inserts or assigns an `i64`
/// column doesn't compile, because the macro checks each bound value against
/// that column. When a value isn't next to a column (like the `{name}` in
/// `name = lower({name})`) you write its type or its column after a colon:
///
/// ```ignore
/// sql!(SELECT id FROM users WHERE name = lower({name: str}))
/// sql!(SELECT id FROM users WHERE name = lower({name: users.name}))
/// ```
///
/// The macro also checks that every column the query names is in the schema,
/// and it rejects comparisons between values of different SQL types, like an
/// integer column and a string. For this it has to know which table each
/// column belongs to. In a query that reads from several tables you qualify
/// every column with its table or alias (`u.name`), and a subquery qualifies
/// the columns it reads from the outer query.
///
/// When you turn the statement into a query you don't need to name the type of
/// its rows. The macro takes each column's type from the schema (or from the
/// dialect, for function calls like `count(*)`), and `.one()`, `.optional()`
/// and `.all()` read the column into an owned value of that type, like a
/// `String` for a `str` column.
///
/// To read a column into a type of your choice you write the type after the
/// column in braces, starting with a colon. Columns whose type the macro can't
/// work out on its own, like `data ->> 'kind'`, need one too:
///
/// ```ignore
/// sql!(SELECT id {: CacheId}, name FROM caches)
/// ```
///
/// You can define a reusable group of columns (a projection) in Rust. Write `{u
/// => fields}` to select the columns in `fields` from the table aliased as `u`.
///
/// ```ignore
/// let fields = (users::id, users::name);
/// sql!(SELECT {u => fields} FROM users AS u WHERE u.id = {id})
/// ```
///
/// A query has to list its columns instead of using `*` because the macro
/// needs to see each one.
///
/// # Differences from plain SQL
///
/// Rust splits the query into tokens before the macro sees it. A few parts of
/// SQL have to be written differently because of that:
///
/// - strings go in double quotes instead of single quotes. To quote an
///   identifier use square brackets instead of double quotes (e.g. `[name]`
///   instead of `"name"`);
/// - blobs can't be written as literals like `x'ab01'`. Bind the bytes instead;
/// - SQL's `--` comments don't work. Use Rust comments instead;
/// - numbers can't have a Rust suffix like `1i64`.
#[proc_macro]
pub fn sql(input: TokenStream) -> TokenStream {
    sql::expand(input.into())
        .unwrap_or_else(|error| {
            // The errors go in a block because each one is a separate
            // `compile_error!`, otherwise a statement with several errors
            // doesn't expand to a single expression.
            let errors = error.into_compile_error();
            quote::quote!({ #errors })
        })
        .into()
}

/// Defines a table and the types of its columns.
///
/// The name before the braces is the table's name in SQL. Queries find the
/// table by this name, and the macro generates a Rust type with that name. Each
/// column inside the braces is followed by a Rust type whose `Encode::Sql` is
/// the column's SQL type:
///
/// ```ignore
/// table!(pub users {
///     id: i64,
///     name: str,
/// });
/// ```
///
/// A column marked `#[named_only]` can only be used by naming it, so an
/// `INSERT` without a column list skips it. A column marked `#[read_only]`
/// can't be written:
///
/// ```ignore
/// table!(pub users {
///     id: i64,
///     #[named_only] #[read_only] name_length: i64,
///     #[named_only] rowid: i64,
/// });
/// ```
#[proc_macro]
pub fn table(input: TokenStream) -> TokenStream {
    table::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Lists the tables of a schema.
///
/// This is how [`sql!`] learns which tables are in a schema. The schema comes
/// first, then the tables defined with [`table!`]:
///
/// ```ignore
/// tables!(Main: users, accounts);
/// ```
#[proc_macro]
pub fn tables(input: TokenStream) -> TokenStream {
    tables::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Defines a view from the SQL that creates it.
///
/// The view's name comes first, then the schema whose tables its `SELECT`
/// reads, then its `CREATE VIEW` statement as a string. Each column of the view
/// gets the type that [`sql!`] infers for it in the `SELECT`:
///
/// ```ignore
/// view!(pub names for Main = "CREATE VIEW names AS SELECT id, name FROM users");
/// ```
///
/// Queries read the view like a table, and they list it in [`tables!`] like
/// one. A view's columns are read-only, and a column whose type can't be
/// inferred has the type `Any`.
#[proc_macro]
pub fn view(input: TokenStream) -> TokenStream {
    view::expand(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
