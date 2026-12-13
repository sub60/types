//! The SQLite dialect, and an in-memory SQLite database.

#[cfg(feature = "sqlite-in-memory")]
pub use in_memory::{InMemorySqlite, InMemorySqliteError};
#[cfg(feature = "sqlite-schema")]
pub use schema::{GenerateTablesError, generate_tables};
use sub60_sql_macros::name;

use crate::typing::{ColumnSql, Cons, HasFunction, Nil, cons};
use crate::{Encode, SqlDialect};

pub struct Sqlite;

impl SqlDialect for Sqlite {
    fn push_placeholder(sql: &mut String, index: usize) {
        sql.push('?');
        sql.push_str(&(index + 1).to_string());
    }
}

/// Declares functions that take exactly the given arguments.
macro_rules! functions {
    ($($name:ident($($arg:ident),*) -> $output:ty;)*) => {$(
        impl<$($arg),*> HasFunction<name!($name), cons!($($arg),*)> for Sqlite
        where
            $($arg: Encode + ?Sized + 'static, $arg::Sql<'static>: ColumnSql,)*
        {
            type Output = $output;
        }
    )*};
}

/// Declares functions that take the given arguments followed by any others.
macro_rules! variadic {
    ($($name:ident($($arg:ident,)* ..) -> $output:ty;)*) => {$(
        impl<$($arg,)* L> HasFunction<name!($name), cons!($($arg),*; L)>
            for Sqlite
        where
            $($arg: Encode + ?Sized + 'static, $arg::Sql<'static>: ColumnSql,)*
        {
            type Output = $output;
        }
    )*};
}

/// Spells the SQL type of the column type `A` without NULL.
macro_rules! non_null {
    ($arg:ident) => {
        <$arg::Sql<'static> as ColumnSql>::NonNull
    };
}

/// Spells the type `T`. It allows NULL if any of the given column types does.
macro_rules! like {
    ($ty:ty;) => { $ty };
    ($ty:ty; $arg:ident $(, $rest:ident)*) => {
        <$arg::Sql<'static> as ColumnSql>::Like<like!($ty; $($rest),*)>
    };
}

// The results of these have the same type whatever the arguments.
functions! {
    changes() -> i64;
    count() -> i64;
    count(A) -> i64;
    cume_dist() -> f64;
    date() -> &'static str;
    datetime() -> &'static str;
    dense_rank() -> i64;
    hex(A) -> &'static str;
    json_quote(A) -> &'static str;
    julianday() -> f64;
    last_insert_rowid() -> i64;
    ntile(A) -> i64;
    percent_rank() -> f64;
    quote(A) -> &'static str;
    random() -> i64;
    randomblob(A) -> &'static [u8];
    rank() -> i64;
    row_number() -> i64;
    soundex(A) -> &'static str;
    sqlite_compileoption_used(A) -> bool;
    sqlite_source_id() -> &'static str;
    sqlite_version() -> &'static str;
    time() -> &'static str;
    total(A) -> f64;
    total_changes() -> i64;
    r#typeof(A) -> &'static str;
    unistr_quote(A) -> &'static str;
    unixepoch() -> i64;
    zeroblob(A) -> &'static [u8];
}

// The results of these are NULL exactly when one of the arguments is.
functions! {
    abs(A) -> like!(non_null!(A); A);
    first_value(A) -> like!(non_null!(A); A);
    glob(A, B) -> like!(bool; A, B);
    instr(A, B) -> like!(i64; A, B);
    json(A) -> like!(&'static str; A);
    json_array_length(A) -> like!(i64; A);
    json_error_position(A) -> like!(i64; A);
    json_patch(A, B) -> like!(&'static str; A, B);
    json_pretty(A) -> like!(&'static str; A);
    json_pretty(A, B) -> like!(&'static str; A, B);
    json_type(A) -> like!(&'static str; A);
    json_valid(A) -> like!(bool; A);
    json_valid(A, B) -> like!(bool; A, B);
    jsonb(A) -> like!(&'static [u8]; A);
    jsonb_patch(A, B) -> like!(&'static [u8]; A, B);
    last_value(A) -> like!(non_null!(A); A);
    length(A) -> like!(i64; A);
    like(A, B) -> like!(bool; A, B);
    like(A, B, C) -> like!(bool; A, B, C);
    likelihood(A, B) -> like!(non_null!(A); A);
    likely(A) -> like!(non_null!(A); A);
    lower(A) -> like!(&'static str; A);
    ltrim(A) -> like!(&'static str; A);
    ltrim(A, B) -> like!(&'static str; A, B);
    octet_length(A) -> like!(i64; A);
    replace(A, B, C) -> like!(&'static str; A, B, C);
    round(A) -> like!(f64; A);
    round(A, B) -> like!(f64; A, B);
    rtrim(A) -> like!(&'static str; A);
    rtrim(A, B) -> like!(&'static str; A, B);
    sign(A) -> like!(i64; A);
    substr(A, B) -> like!(&'static str; A, B);
    substr(A, B, C) -> like!(&'static str; A, B, C);
    substring(A, B) -> like!(&'static str; A, B);
    substring(A, B, C) -> like!(&'static str; A, B, C);
    trim(A) -> like!(&'static str; A);
    trim(A, B) -> like!(&'static str; A, B);
    unistr(A) -> like!(&'static str; A);
    unlikely(A) -> like!(non_null!(A); A);
    upper(A) -> like!(&'static str; A);
}

// The results of these can also be NULL when no argument is: aggregates over
// no rows, windows that end before a row, and bad input.
functions! {
    avg(A) -> Option<f64>;
    group_concat(A) -> Option<&'static str>;
    group_concat(A, B) -> Option<&'static str>;
    json_array_length(A, B) -> Option<i64>;
    json_type(A, B) -> Option<&'static str>;
    lag(A) -> Option<non_null!(A)>;
    lag(A, B) -> Option<non_null!(A)>;
    lead(A) -> Option<non_null!(A)>;
    lead(A, B) -> Option<non_null!(A)>;
    max(A) -> Option<non_null!(A)>;
    min(A) -> Option<non_null!(A)>;
    nth_value(A, B) -> Option<non_null!(A)>;
    nullif(A, B) -> Option<non_null!(A)>;
    sqlite_compileoption_get(A) -> Option<&'static str>;
    sqlite_offset(A) -> Option<i64>;
    string_agg(A, B) -> Option<&'static str>;
    sum(A) -> Option<non_null!(A)>;
    timediff(A, B) -> Option<&'static str>;
    unhex(A) -> Option<&'static [u8]>;
    unhex(A, B) -> Option<&'static [u8]>;
    unicode(A) -> Option<i64>;
}

// Aggregates of JSON are an empty array or object over no rows.
functions! {
    json_group_array(A) -> &'static str;
    json_group_object(A, B) -> &'static str;
    jsonb_group_array(A) -> &'static [u8];
    jsonb_group_object(A, B) -> &'static [u8];
}

// The date functions return NULL for a time or a modifier they can't read.
variadic! {
    char(..) -> &'static str;
    concat(A, ..) -> &'static str;
    concat_ws(A, B, ..) -> like!(&'static str; A);
    date(A, ..) -> Option<&'static str>;
    datetime(A, ..) -> Option<&'static str>;
    format(A, ..) -> like!(&'static str; A);
    json_array(..) -> &'static str;
    json_insert(A, ..) -> like!(&'static str; A);
    json_object(..) -> &'static str;
    json_remove(A, ..) -> like!(&'static str; A);
    json_replace(A, ..) -> like!(&'static str; A);
    json_set(A, ..) -> like!(&'static str; A);
    jsonb_array(..) -> &'static [u8];
    jsonb_insert(A, ..) -> like!(&'static [u8]; A);
    jsonb_object(..) -> &'static [u8];
    jsonb_remove(A, ..) -> like!(&'static [u8]; A);
    jsonb_replace(A, ..) -> like!(&'static [u8]; A);
    jsonb_set(A, ..) -> like!(&'static [u8]; A);
    julianday(A, ..) -> Option<f64>;
    printf(A, ..) -> like!(&'static str; A);
    strftime(A, ..) -> Option<&'static str>;
    time(A, ..) -> Option<&'static str>;
    unixepoch(A, ..) -> Option<i64>;
}

// The functions below return one of their arguments. Their impls require those
// arguments to have the same SQL type.

// `coalesce` and `ifnull` take the type of their last argument. Their result is
// only NULL if every argument is.
impl<A, B> HasFunction<name!(coalesce), Cons<A, Cons<B, Nil>>> for Sqlite
where
    A: Encode + ?Sized + 'static,
    B: Encode + ?Sized + 'static,
    A::Sql<'static>: ColumnSql<NonNull = non_null!(B)>,
    B::Sql<'static>: ColumnSql,
{
    type Output = like!(non_null!(B); B);
}

impl<A, B, C, L> HasFunction<name!(coalesce), Cons<A, Cons<B, Cons<C, L>>>>
    for Sqlite
where
    Self: HasFunction<name!(coalesce), Cons<B, Cons<C, L>>>,
    A: Encode + ?Sized + 'static,
    B: ?Sized,
    C: ?Sized,
    A::Sql<'static>:
        ColumnSql<
            NonNull = <<Self as HasFunction<
                name!(coalesce),
                Cons<B, Cons<C, L>>,
            >>::Output as ColumnSql>::NonNull,
        >,
    <Self as HasFunction<name!(coalesce), Cons<B, Cons<C, L>>>>::Output:
        ColumnSql,
{
    type Output =
        <Self as HasFunction<name!(coalesce), Cons<B, Cons<C, L>>>>::Output;
}

impl<A, B> HasFunction<name!(ifnull), Cons<A, Cons<B, Nil>>> for Sqlite
where
    A: Encode + ?Sized + 'static,
    B: Encode + ?Sized + 'static,
    A::Sql<'static>: ColumnSql<NonNull = non_null!(B)>,
    B::Sql<'static>: ColumnSql,
{
    type Output = like!(non_null!(B); B);
}

// `iif` and its alias `if` take pairs of a condition and a value, then an
// optional value for when no condition holds. Without that last value, the
// result is NULL when no condition holds.
macro_rules! conditional {
    ($($name:ident),*) => {$(
        impl<C, V> HasFunction<name!($name), Cons<C, Cons<V, Nil>>> for Sqlite
        where
            C: ?Sized,
            V: Encode + ?Sized + 'static,
            V::Sql<'static>: ColumnSql,
        {
            type Output = Option<non_null!(V)>;
        }

        impl<C, V, E> HasFunction<name!($name), Cons<C, Cons<V, Cons<E, Nil>>>>
            for Sqlite
        where
            C: ?Sized,
            V: Encode + ?Sized + 'static,
            E: Encode + ?Sized + 'static,
            V::Sql<'static>: ColumnSql,
            E::Sql<'static>: ColumnSql<NonNull = non_null!(V)>,
        {
            type Output = like!(non_null!(V); V, E);
        }

        impl<C, V, D, W, L>
            HasFunction<name!($name), Cons<C, Cons<V, Cons<D, Cons<W, L>>>>>
            for Sqlite
        where
            Self: HasFunction<name!($name), Cons<D, Cons<W, L>>>,
            C: ?Sized,
            D: ?Sized,
            W: ?Sized,
            V: Encode + ?Sized + 'static,
            V::Sql<'static>: ColumnSql<
                NonNull = <<Self as HasFunction<
                    name!($name),
                    Cons<D, Cons<W, L>>,
                >>::Output as ColumnSql>::NonNull,
            >,
            <Self as HasFunction<name!($name), Cons<D, Cons<W, L>>>>::Output:
                ColumnSql + Sized,
        {
            type Output = like!(
                <Self as HasFunction<name!($name), Cons<D, Cons<W, L>>>>::Output;
                V
            );
        }
    )*};
}

conditional!(iif, r#if);

// `max` and `min` with several arguments return the largest or the smallest
// one, or NULL if any is NULL. With one argument they're aggregates.
macro_rules! extremum {
    ($($name:ident),*) => {$(
        impl<A, B> HasFunction<name!($name), Cons<A, Cons<B, Nil>>> for Sqlite
        where
            A: Encode + ?Sized + 'static,
            B: Encode + ?Sized + 'static,
            A::Sql<'static>: ColumnSql,
            B::Sql<'static>: ColumnSql<NonNull = non_null!(A)>,
        {
            type Output = like!(non_null!(A); A, B);
        }

        impl<A, B, C, L> HasFunction<name!($name), Cons<A, Cons<B, Cons<C, L>>>>
            for Sqlite
        where
            Self: HasFunction<name!($name), Cons<B, Cons<C, L>>>,
            A: Encode + ?Sized + 'static,
            B: ?Sized,
            C: ?Sized,
            A::Sql<'static>: ColumnSql<
                NonNull = <<Self as HasFunction<
                    name!($name),
                    Cons<B, Cons<C, L>>,
                >>::Output as ColumnSql>::NonNull,
            >,
            <Self as HasFunction<name!($name), Cons<B, Cons<C, L>>>>::Output:
                ColumnSql + Sized,
        {
            type Output = like!(
                <Self as HasFunction<name!($name), Cons<B, Cons<C, L>>>>::Output;
                A
            );
        }
    )*};
}

extremum!(max, min);

// `lag` and `lead` with a default return it when the window ends before the
// row.
macro_rules! offset {
    ($($name:ident),*) => {$(
        impl<A, B, C> HasFunction<name!($name), Cons<A, Cons<B, Cons<C, Nil>>>>
            for Sqlite
        where
            A: Encode + ?Sized + 'static,
            B: ?Sized,
            C: Encode + ?Sized + 'static,
            A::Sql<'static>: ColumnSql,
            C::Sql<'static>: ColumnSql<NonNull = non_null!(A)>,
        {
            type Output = like!(non_null!(A); A, C);
        }
    )*};
}

offset!(lag, lead);

#[cfg(feature = "sqlite-in-memory")]
mod in_memory {
    use core::{error, fmt};
    use std::sync::{Mutex, PoisonError};

    use rusqlite::types::{self, Assign, ToSql};

    use super::Sqlite;
    use crate::batch::{Decoder, ResultSets, Rows};
    use crate::{
        Batch,
        Database,
        Db,
        FetchError,
        Schema,
        Statement,
        Value,
        ValueRef,
    };

    pub struct InMemorySqlite {
        connection: Mutex<rusqlite::Connection>,
    }

    /// The error returned when a query on an [`InMemorySqlite`] fails.
    #[derive(Debug)]
    pub enum InMemorySqliteError {
        Fetch(FetchError),
        Sqlite(rusqlite::Error),
    }

    struct InMemoryResultSets<'c, I> {
        connection: &'c rusqlite::Connection,
        statements: I,
        prepared: Option<rusqlite::Statement<'c>>,
    }

    struct InMemoryRows<'r> {
        rows: rusqlite::Rows<'r>,
    }

    struct InMemoryRow<'r> {
        row: &'r rusqlite::Row<'r>,
        column: usize,
        num_columns: usize,
    }

    impl InMemorySqlite {
        /// Creates a new [`InMemorySqlite`] for the schema `S`.
        ///
        /// The database creates its tables by running the SQL in `schema`, and
        /// it enforces foreign keys.
        ///
        /// # Panics
        ///
        /// This function panics if SQLite fails to run `schema`.
        pub fn new<S: Schema<Dialect = Sqlite>>(
            schema: &str,
        ) -> Database<Self, S> {
            let connection = rusqlite::Connection::open_in_memory()
                .expect("SQLite can always open an in-memory database");

            connection
                .pragma_update(None, "foreign_keys", true)
                .expect("SQLite supports foreign keys");

            connection.execute_batch(schema).expect("the schema is valid");

            Database::new(Self { connection: Mutex::new(connection) })
        }

        fn run_sync<'a, B>(
            &self,
            batch: B,
        ) -> Result<B::Output, InMemorySqliteError>
        where
            B: Batch<'a, Schema: Schema<Dialect = Sqlite>>,
        {
            let mut connection =
                self.connection.lock().unwrap_or_else(PoisonError::into_inner);

            let (statements, decoder) = batch.split();

            let transaction = connection.transaction()?;

            let mut result_sets = InMemoryResultSets {
                connection: &transaction,
                statements,
                prepared: None,
            };

            let output = decoder.decode(&mut result_sets)?;

            assert!(
                result_sets.statements.next().is_none(),
                "a batch decodes the result set of every statement",
            );

            drop(result_sets);

            transaction.commit()?;

            Ok(output)
        }
    }

    impl<S: Schema<Dialect = Sqlite>> Database<InMemorySqlite, S> {
        /// Runs a batch synchronously.
        pub fn run_sync<'a, B: Batch<'a, Schema = S>>(
            &self,
            batch: B,
        ) -> Result<B::Output, InMemorySqliteError> {
            self.db().run_sync(batch)
        }
    }

    impl Db for InMemorySqlite {
        type Dialect = Sqlite;
        type Error = InMemorySqliteError;

        async fn run<'a, B>(&self, batch: B) -> Result<B::Output, Self::Error>
        where
            B: Batch<'a, Schema: Schema<Dialect = Sqlite>> + Send,
        {
            self.run_sync(batch)
        }
    }

    impl<'a, S, I> ResultSets for InMemoryResultSets<'_, I>
    where
        S: Schema,
        I: Iterator<Item = Statement<'a, S>>,
    {
        type Error = InMemorySqliteError;
        type Rows<'r>
            = InMemoryRows<'r>
        where
            Self: 'r;

        fn next(&mut self) -> Result<InMemoryRows<'_>, Self::Error> {
            let statement = self
                .statements
                .next()
                .expect("a batch decodes one result set per statement");

            let prepared = self
                .prepared
                .insert(self.connection.prepare(&statement.to_sql())?);

            let mut params = Vec::new();
            statement.encode_params(&mut |value| params.push(value));

            let rows = prepared.query(rusqlite::params_from_iter(params))?;

            Ok(InMemoryRows { rows })
        }
    }

    impl Rows for InMemoryRows<'_> {
        type Error = InMemorySqliteError;
        type Row<'r>
            = InMemoryRow<'r>
        where
            Self: 'r;

        fn next(&mut self) -> Option<Result<InMemoryRow<'_>, Self::Error>> {
            match self.rows.next() {
                Ok(Some(row)) => Some(Ok(InMemoryRow {
                    row,
                    column: 0,
                    num_columns: row.as_ref().column_count(),
                })),
                Ok(None) => None,
                Err(error) => Some(Err(error.into())),
            }
        }
    }

    impl<'r> Iterator for InMemoryRow<'r> {
        type Item = ValueRef<'r>;

        fn next(&mut self) -> Option<ValueRef<'r>> {
            if self.column == self.num_columns {
                return None;
            }

            let row: &'r rusqlite::Row<'r> = self.row;

            let value = match row
                .get_ref(self.column)
                .expect("the column is within the row")
            {
                types::ValueRef::Blob(blob) => ValueRef::Blob(blob),
                types::ValueRef::Integer(int) => ValueRef::Integer(int),
                types::ValueRef::Null => ValueRef::Null,
                types::ValueRef::Real(real) => ValueRef::Real(real),
                types::ValueRef::Text(text) => ValueRef::Text(text),
            };

            self.column += 1;

            Some(value)
        }
    }

    impl fmt::Display for InMemorySqliteError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Fetch(error) => error.fmt(f),
                Self::Sqlite(error) => error.fmt(f),
            }
        }
    }

    impl error::Error for InMemorySqliteError {
        fn source(&self) -> Option<&(dyn error::Error + 'static)> {
            match self {
                Self::Fetch(error) => error.source(),
                Self::Sqlite(error) => error.source(),
            }
        }
    }

    impl From<FetchError> for InMemorySqliteError {
        fn from(error: FetchError) -> Self {
            Self::Fetch(error)
        }
    }

    impl From<rusqlite::Error> for InMemorySqliteError {
        fn from(error: rusqlite::Error) -> Self {
            Self::Sqlite(error)
        }
    }

    impl ToSql for Value<'_> {
        fn to_sql(&self, assign: Assign<'_>) -> rusqlite::Result<()> {
            let value = match self {
                Self::Blob(blob) => types::ValueRef::Blob(blob),
                Self::Integer(int) => types::ValueRef::Integer(*int),
                Self::Null => types::ValueRef::Null,
                Self::Real(real) => types::ValueRef::Real(*real),
                Self::Text(text) => types::ValueRef::Text(text.as_bytes()),
            };

            value.to_sql(assign)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::Statement;

        const SCHEMA: &str = "
            CREATE TABLE users (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL
            );
        ";

        struct Users;

        impl Schema for Users {
            type Dialect = Sqlite;
        }

        #[test]
        fn execute_reports_constraint_violations() {
            let db = InMemorySqlite::new::<Users>(SCHEMA);

            let query = Statement::new(
                &["INSERT INTO users (id, name) VALUES (1, NULL)"],
                (),
            )
            .execute();

            let error = db.run_sync(query).unwrap_err();

            assert!(
                matches!(error, InMemorySqliteError::Sqlite(_)),
                "{error:?}",
            );
        }
    }
}

#[cfg(feature = "sqlite-schema")]
mod schema {
    use core::fmt::{self, Write};
    use core::{any, error};

    use super::Sqlite;
    use crate::Schema;

    const KEYWORDS: &[&str] = &[
        "abstract", "as", "async", "await", "become", "box", "break", "const",
        "continue", "do", "dyn", "else", "enum", "extern", "false", "final",
        "fn", "for", "gen", "if", "impl", "in", "let", "loop", "macro",
        "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
        "return", "static", "struct", "trait", "true", "try", "type", "typeof",
        "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
    ];

    /// The error returned when [`generate_tables`] can't declare the tables of
    /// a schema.
    #[derive(Debug)]
    pub enum GenerateTablesError {
        /// SQLite failed to run the schema's SQL.
        Sqlite(rusqlite::Error),
        /// The name of a table or of a column isn't a Rust identifier.
        Name(String),
        /// A column's declared type isn't `INTEGER`, `REAL`, `TEXT`, `BLOB`,
        /// `BLOB(N)` or `BOOLEAN`.
        Type { table: String, column: String, declared: String },
    }

    /// Generates the `table!` and `tables!` calls that declare the tables and
    /// views created by the SQL in `sql` for the schema `S`.
    ///
    /// ```
    /// # use sub60_sql::Schema;
    /// # use sub60_sql::sqlite::{Sqlite, generate_tables};
    /// struct Users;
    ///
    /// impl Schema for Users {
    ///     type Dialect = Sqlite;
    /// }
    ///
    /// let sql = "CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT);";
    ///
    /// assert_eq!(
    ///     generate_tables::<Users>(sql).unwrap(),
    ///     "\
    /// ::sub60_sql::table!(pub users {
    ///     id: i64,
    ///     name: Option<&'static str>,
    ///     #[named_only] rowid: i64,
    /// });
    ///
    /// ::sub60_sql::tables!(Users:
    ///     users,
    /// );
    /// ",
    /// );
    /// ```
    #[expect(clippy::too_many_lines)]
    pub fn generate_tables<S: Schema<Dialect = Sqlite>>(
        sql: &str,
    ) -> Result<String, GenerateTablesError> {
        // The generated file names the schema by its last path segment because
        // the full path starts with the crate's name, which code inside that
        // crate has to write as `crate`.
        let schema = any::type_name::<S>()
            .rsplit("::")
            .next()
            .expect("a type name has at least one segment");

        let connection = rusqlite::Connection::open_in_memory()?;

        connection.execute_batch(sql)?;

        // The shadow tables that store the data of virtual tables are left out
        // because only the virtual tables' modules use them.
        let tables = connection
            .prepare(
                "SELECT s.name, s.sql, l.type, l.wr
                 FROM sqlite_schema AS s
                 JOIN pragma_table_list AS l
                   ON l.schema = 'main' AND l.name = s.name
                 WHERE l.type IN ('table', 'view', 'virtual')
                   AND s.name NOT LIKE 'sqlite\\_%' ESCAPE '\\'
                 ORDER BY s.rowid",
            )?
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, bool>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut columns = connection.prepare(
            "SELECT name, type, \"notnull\", pk, hidden
             FROM pragma_table_xinfo(?1)
             ORDER BY cid",
        )?;

        let mut generated = String::new();

        let mut names = Vec::new();

        for (table, create, kind, without_rowid) in tables {
            let name = identifier(&table)?;

            if !generated.is_empty() {
                generated.push('\n');
            }

            // SQLite doesn't know whether the columns of a view can be NULL,
            // so `view!` infers their types from the view's `SELECT`.
            if kind == "view" {
                writeln!(
                    generated,
                    "::sub60_sql::view!(pub {name} for {schema} = {create:?});",
                )?;
                names.push(name);
                continue;
            }

            let columns = columns
                .query_map([&table], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, bool>(2)?,
                        row.get::<_, i64>(3)? > 0,
                        row.get::<_, i64>(4)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let keys = columns.iter().filter(|column| column.3).count();

            writeln!(generated, "::sub60_sql::table!(pub {name} {{")?;

            for (column, declared, not_null, is_key, hidden) in &columns {
                // A key can be NULL in SQLite unless the table is `WITHOUT
                // ROWID` or the key is the `INTEGER PRIMARY KEY` that stands
                // for the rowid.
                let is_rowid = *is_key
                    && !without_rowid
                    && keys == 1
                    && declared.eq_ignore_ascii_case("INTEGER");

                let not_null =
                    *not_null || (*is_key && without_rowid) || is_rowid;

                // A column without a declared type holds values of any type.
                // So does a column of a virtual table because SQLite doesn't
                // check the types that virtual tables declare.
                let ty = if declared.is_empty() || kind == "virtual" {
                    "::sub60_sql::Any".to_owned()
                } else if let Some(ty) = rust_type(declared, not_null) {
                    ty
                } else {
                    return Err(GenerateTablesError::Type {
                        table,
                        column: column.clone(),
                        declared: declared.clone(),
                    });
                };

                // `pragma_table_xinfo` marks the hidden columns of virtual
                // tables with 1, and generated columns with 2 or 3. SQLite's
                // positional `INSERT`s skip generated columns too.
                let attributes = match hidden {
                    0 => "",
                    1 => "#[named_only] ",
                    _ => "#[named_only] #[read_only] ",
                };

                writeln!(
                    generated,
                    "    {attributes}{}: {ty},",
                    identifier(column)?,
                )?;
            }

            // A column named `rowid` takes the place of the table's rowid.
            if !without_rowid
                && !columns
                    .iter()
                    .any(|column| column.0.eq_ignore_ascii_case("rowid"))
            {
                generated.push_str("    #[named_only] rowid: i64,\n");
            }

            generated.push_str("});\n");

            names.push(name);
        }

        if !generated.is_empty() {
            generated.push('\n');
        }

        writeln!(generated, "::sub60_sql::tables!({schema}:")?;

        for name in names {
            writeln!(generated, "    {name},")?;
        }

        generated.push_str(");\n");

        Ok(generated)
    }

    /// Returns how Rust writes the identifier named `name`.
    fn identifier(name: &str) -> Result<String, GenerateTablesError> {
        let mut chars = name.chars();

        let is_identifier = name != "_"
            && chars
                .next()
                .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
            && chars.all(|c| c == '_' || c.is_ascii_alphanumeric());

        if !is_identifier || matches!(name, "crate" | "self" | "Self" | "super")
        {
            return Err(GenerateTablesError::Name(name.to_owned()));
        }

        if KEYWORDS.contains(&name) {
            Ok(format!("r#{name}"))
        } else {
            Ok(name.to_owned())
        }
    }

    /// Returns the Rust type of a column with the declared type `declared`,
    /// or `None` if the type has no Rust type.
    fn rust_type(declared: &str, not_null: bool) -> Option<String> {
        let declared = declared
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect::<String>()
            .to_ascii_uppercase();

        let (ty, is_sized) = match declared.as_str() {
            "INTEGER" => ("i64".to_owned(), true),
            "REAL" => ("f64".to_owned(), true),
            "TEXT" => ("str".to_owned(), false),
            "BLOB" => ("[u8]".to_owned(), false),
            "BOOLEAN" => ("bool".to_owned(), true),
            _ => {
                let size = declared
                    .strip_prefix("BLOB(")?
                    .strip_suffix(')')?
                    .parse::<usize>()
                    .ok()?;
                (format!("[u8; {size}]"), true)
            },
        };

        // `Option` needs a sized type, so nullable text and blobs are
        // references.
        Some(match (not_null, is_sized) {
            (true, _) => ty,
            (false, true) => format!("Option<{ty}>"),
            (false, false) => format!("Option<&'static {ty}>"),
        })
    }

    impl From<rusqlite::Error> for GenerateTablesError {
        fn from(error: rusqlite::Error) -> Self {
            Self::Sqlite(error)
        }
    }

    impl From<fmt::Error> for GenerateTablesError {
        fn from(_: fmt::Error) -> Self {
            unreachable!("writing to a `String` can't fail")
        }
    }

    impl fmt::Display for GenerateTablesError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Sqlite(error) => {
                    write!(f, "SQLite failed to run the schema: {error}")
                },
                Self::Name(name) => {
                    write!(f, "`{name}` isn't a Rust identifier")
                },
                Self::Type { table, column, declared } => write!(
                    f,
                    "`{table}.{column}` has the type `{declared}`, which has \
                     no Rust type"
                ),
            }
        }
    }

    impl error::Error for GenerateTablesError {
        fn source(&self) -> Option<&(dyn error::Error + 'static)> {
            match self {
                Self::Sqlite(error) => Some(error),
                _ => None,
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        struct Users;

        impl Schema for Users {
            type Dialect = Sqlite;
        }

        #[test]
        #[expect(clippy::too_many_lines)]
        fn tables_follow_the_schema() {
            let sql = "
                CREATE TABLE users (
                    id INTEGER PRIMARY KEY,
                    name TEXT NOT NULL,
                    bio TEXT,
                    avatar BLOB,
                    public_id BLOB(16) NOT NULL,
                    previous_id blob (16),
                    score REAL,
                    suspended BOOLEAN NOT NULL DEFAULT FALSE
                );

                CREATE TABLE events (
                    type TEXT PRIMARY KEY,
                    user_id INTEGER NOT NULL REFERENCES users (id),
                    payload
                );

                CREATE TABLE nars (
                    hash BLOB PRIMARY KEY,
                    size INTEGER NOT NULL
                ) WITHOUT ROWID;

                CREATE TABLE logins (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    user_id INTEGER NOT NULL,
                    doubled INTEGER AS (id * 2),
                    rowid INTEGER NOT NULL
                );

                CREATE VIRTUAL TABLE users_fts USING fts5 (name);

                CREATE VIEW names AS SELECT name FROM users;
            ";

            assert_eq!(
                generate_tables::<Users>(sql).unwrap(),
                "\
::sub60_sql::table!(pub users {
    id: i64,
    name: str,
    bio: Option<&'static str>,
    avatar: Option<&'static [u8]>,
    public_id: [u8; 16],
    previous_id: Option<[u8; 16]>,
    score: Option<f64>,
    suspended: bool,
    #[named_only] rowid: i64,
});

::sub60_sql::table!(pub events {
    r#type: Option<&'static str>,
    user_id: i64,
    payload: ::sub60_sql::Any,
    #[named_only] rowid: i64,
});

::sub60_sql::table!(pub nars {
    hash: [u8],
    size: i64,
});

::sub60_sql::table!(pub logins {
    id: i64,
    user_id: i64,
    #[named_only] #[read_only] doubled: Option<i64>,
    rowid: i64,
});

::sub60_sql::table!(pub users_fts {
    name: ::sub60_sql::Any,
    #[named_only] users_fts: ::sub60_sql::Any,
    #[named_only] rank: ::sub60_sql::Any,
    #[named_only] rowid: i64,
});

::sub60_sql::view!(pub names for Users = \"CREATE VIEW names AS SELECT name \
                 FROM users\");

::sub60_sql::tables!(Users:
    users,
    events,
    nars,
    logins,
    users_fts,
    names,
);
"
            );
        }

        #[test]
        fn unsupported_columns_are_errors() {
            let error = |sql| generate_tables::<Users>(sql).unwrap_err();

            assert!(matches!(
                error("CREATE TABLE users (id NUMERIC);"),
                GenerateTablesError::Type { declared, .. } if declared == "NUMERIC"
            ));

            assert!(matches!(
                error("CREATE TABLE \"user list\" (id INTEGER);"),
                GenerateTablesError::Name(name) if name == "user list"
            ));

            assert!(matches!(
                error("CREATE TABLE users (self INTEGER);"),
                GenerateTablesError::Name(name) if name == "self"
            ));

            assert!(matches!(
                error("CREATE TABLE users (id INTEGER"),
                GenerateTablesError::Sqlite(_)
            ));
        }
    }
}
