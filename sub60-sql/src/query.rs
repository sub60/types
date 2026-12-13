use core::marker::PhantomData;
use core::panic::Location;
use core::{error, fmt, slice};

use crate::typing::{NoColumns, ReadInto, Unchecked};
use crate::{DecodeError, FromRow, Schema, SqlDialect, SqlType, Value};

pub struct Statement<'a, S, C = Unchecked> {
    fragments: &'static [&'static str],
    location: &'static Location<'static>,
    params: Box<[Param<'a>]>,
    schema: PhantomData<fn() -> S>,
    /// The types of the statement's output columns.
    columns: PhantomData<fn() -> C>,
}

pub enum Param<'a> {
    Single(Value<'a>),
    List(Box<[Value<'a>]>),
}

pub struct Query<'a, S, F> {
    statement: Statement<'a, S>,
    fetch: F,
}

pub trait Fetch {
    type Row: FromRow;

    type Output;

    fn fetch<E: From<FetchError>>(
        rows: impl Iterator<Item = Result<Self::Row, E>>,
    ) -> Result<Self::Output, E>;
}

/// A [`Fetch`] expecting exactly one row.
pub struct One<R>(PhantomData<fn() -> R>);

/// A [`Fetch`] expecting at most one row.
pub struct Optional<R>(PhantomData<fn() -> R>);

/// A [`Fetch`] returning every row.
pub struct All<R>(PhantomData<fn() -> R>);

/// A [`Fetch`] expecting no rows.
pub struct Execute;

/// The error returned when failing to turn a query's rows into its output.
#[derive(Debug)]
pub enum FetchError {
    DecodeRow { index: usize, error: DecodeRowError },
    MissingRow,
    UnexpectedRow,
}

/// The error returned when failing to decode a row of a query.
#[derive(Debug)]
pub enum DecodeRowError {
    DecodeColumn { index: usize, error: DecodeError },
    MissingColumn { index: usize },
    UnusedColumns { num_decoded: usize, num_unused: usize },
}

impl<'a, S: Schema> Statement<'a, S> {
    /// Creates a statement from the SQL around its parameters and their
    /// values.
    #[track_caller]
    pub fn new<const F: usize, const P: usize>(
        fragments: &'static [&'static str; F],
        params: [Param<'a>; P],
    ) -> Self {
        const {
            assert!(
                F == P + 1,
                "a statement has one more fragment than it has parameters",
            );
        }

        Self {
            fragments,
            location: Location::caller(),
            params: Box::new(params),
            schema: PhantomData,
            columns: PhantomData,
        }
    }

    #[doc(hidden)]
    pub fn with_columns<C>(self, _: C) -> Statement<'a, S, C> {
        Statement {
            fragments: self.fragments,
            location: self.location,
            params: self.params,
            schema: PhantomData,
            columns: PhantomData,
        }
    }
}

impl<'a, S: Schema, C> Statement<'a, S, C> {
    /// Turns the statement into a query returning every row.
    pub fn all<R: FromRow>(self) -> Query<'a, S, All<R>>
    where
        C: ReadInto<R>,
    {
        Query::new(self.unchecked(), All(PhantomData))
    }

    /// Turns the statement into a query expecting no rows.
    pub fn execute(self) -> Query<'a, S, Execute>
    where
        C: NoColumns,
    {
        Query::new(self.unchecked(), Execute)
    }

    /// Turns the statement into a query expecting exactly one row.
    pub fn one<R: FromRow>(self) -> Query<'a, S, One<R>>
    where
        C: ReadInto<R>,
    {
        Query::new(self.unchecked(), One(PhantomData))
    }

    /// Turns the statement into a query expecting at most one row.
    pub fn optional<R: FromRow>(self) -> Query<'a, S, Optional<R>>
    where
        C: ReadInto<R>,
    {
        Query::new(self.unchecked(), Optional(PhantomData))
    }

    /// The place in the source code where the statement was created.
    #[cfg_attr(not(feature = "d1"), expect(dead_code))]
    pub(crate) fn location(&self) -> &'static Location<'static> {
        self.location
    }

    #[cfg_attr(
        not(any(feature = "d1", feature = "sqlite-in-memory")),
        expect(dead_code)
    )]
    pub(crate) fn params(&self) -> impl Iterator<Item = &Value<'a>> {
        self.params.iter().flat_map(Param::values)
    }

    #[cfg_attr(
        not(any(feature = "d1", feature = "sqlite-in-memory")),
        expect(dead_code)
    )]
    pub(crate) fn to_sql(&self) -> String {
        let (first, rest) = self
            .fragments
            .split_first()
            .expect("a statement has at least one fragment");

        let mut sql = String::from(*first);

        let mut index = 0;

        for (param, fragment) in self.params.iter().zip(rest) {
            for position in 0..param.values().len() {
                if position > 0 {
                    sql.push_str(", ");
                }
                S::Dialect::push_placeholder(&mut sql, index);
                index += 1;
            }
            sql.push_str(fragment);
        }

        sql
    }

    fn unchecked(self) -> Statement<'a, S> {
        Statement {
            fragments: self.fragments,
            location: self.location,
            params: self.params,
            schema: PhantomData,
            columns: PhantomData,
        }
    }
}

impl<'a> Param<'a> {
    fn values(&self) -> &[Value<'a>] {
        match self {
            Self::Single(value) => slice::from_ref(value),
            Self::List(values) => values,
        }
    }
}

impl<'a, S, F> Query<'a, S, F> {
    pub(crate) fn into_parts(self) -> (Statement<'a, S>, F) {
        (self.statement, self.fetch)
    }

    fn new(statement: Statement<'a, S>, fetch: F) -> Self {
        Self { statement, fetch }
    }
}

impl<R: FromRow> Fetch for One<R> {
    type Row = R;
    type Output = R;

    fn fetch<E: From<FetchError>>(
        rows: impl Iterator<Item = Result<R, E>>,
    ) -> Result<R, E> {
        Optional::<R>::fetch(rows)?.ok_or_else(|| FetchError::MissingRow.into())
    }
}

impl<R: FromRow> Fetch for Optional<R> {
    type Row = R;
    type Output = Option<R>;

    fn fetch<E: From<FetchError>>(
        mut rows: impl Iterator<Item = Result<R, E>>,
    ) -> Result<Option<R>, E> {
        let Some(row) = rows.next().transpose()? else { return Ok(None) };

        match rows.next().transpose()? {
            None => Ok(Some(row)),
            Some(_) => Err(FetchError::UnexpectedRow.into()),
        }
    }
}

impl<R: FromRow> Fetch for All<R> {
    type Row = R;
    type Output = Vec<R>;

    fn fetch<E: From<FetchError>>(
        rows: impl Iterator<Item = Result<R, E>>,
    ) -> Result<Vec<R>, E> {
        rows.collect()
    }
}

impl Fetch for Execute {
    type Row = ();
    type Output = ();

    fn fetch<E: From<FetchError>>(
        mut rows: impl Iterator<Item = Result<(), E>>,
    ) -> Result<(), E> {
        match rows.next().transpose()? {
            None => Ok(()),
            Some(()) => Err(FetchError::UnexpectedRow.into()),
        }
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DecodeRow { index, error } => {
                write!(f, "row {index}: {error}")
            },
            Self::MissingRow => write!(f, "the query returned no rows"),
            Self::UnexpectedRow => {
                write!(f, "the query returned more rows than expected")
            },
        }
    }
}

impl error::Error for FetchError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::DecodeRow { error, .. } => Some(error),
            Self::MissingRow | Self::UnexpectedRow => None,
        }
    }
}

impl fmt::Display for DecodeRowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DecodeColumn { index, error } => {
                write!(f, "column {index}: {error}")
            },
            Self::MissingColumn { index } => {
                write!(f, "the row has no column {index}")
            },
            Self::UnusedColumns { num_decoded, num_unused } => write!(
                f,
                "the row has {num_unused} more columns than the {num_decoded} \
                 decoded",
            ),
        }
    }
}

impl error::Error for DecodeRowError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::DecodeColumn { error, .. } => Some(error),
            Self::MissingColumn { .. } | Self::UnusedColumns { .. } => None,
        }
    }
}

impl<'a, T: SqlType + 'a> From<T> for Param<'a> {
    fn from(sql: T) -> Self {
        Self::Single(sql.into_value())
    }
}

impl<'a, T: SqlType + 'a> FromIterator<T> for Param<'a> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self::List(iter.into_iter().map(SqlType::into_value).collect())
    }
}

#[cfg(all(test, feature = "sqlite-in-memory"))]
mod tests {
    use super::*;
    use crate::sqlite::{InMemorySqlite, InMemorySqliteError, Sqlite};
    use crate::{Encode, Schema};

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
    fn one_returns_the_row() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (", ", ", ")"],
            [1i64.encode().into(), "john".encode().into()],
        )
        .execute();

        db.run_sync(insert).unwrap();

        let query = Statement::new(
            &["SELECT id, name FROM users WHERE id = ", ""],
            [1i64.encode().into()],
        )
        .one::<(i64, String)>();

        assert_eq!(db.run_sync(query).unwrap(), (1, "john".to_owned()));
    }

    #[test]
    fn one_rejects_no_rows() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let query = Statement::new(&["SELECT id FROM users"], []).one::<i64>();

        let error = db.run_sync(query).unwrap_err();

        assert!(
            matches!(error, InMemorySqliteError::Fetch(FetchError::MissingRow)),
            "{error:?}",
        );
    }

    #[test]
    fn optional_returns_none_for_no_rows() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let query =
            Statement::new(&["SELECT id FROM users"], []).optional::<i64>();

        assert_eq!(db.run_sync(query).unwrap(), None);
    }

    #[test]
    fn optional_rejects_two_rows() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john'), (2, 'jack')"],
            [],
        )
        .execute();

        db.run_sync(insert).unwrap();

        let query =
            Statement::new(&["SELECT id FROM users"], []).optional::<i64>();

        let error = db.run_sync(query).unwrap_err();

        assert!(
            matches!(
                error,
                InMemorySqliteError::Fetch(FetchError::UnexpectedRow),
            ),
            "{error:?}",
        );
    }

    #[test]
    fn all_returns_rows_in_order() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john'), (2, 'jack')"],
            [],
        )
        .execute();

        db.run_sync(insert).unwrap();

        let query = Statement::new(&["SELECT name FROM users ORDER BY id"], [])
            .all::<String>();

        assert_eq!(db.run_sync(query).unwrap(), ["john", "jack"]);
    }

    #[test]
    fn list_param_binds_each_value() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john'), (2, 'jack'), \
               (3, 'jill')"],
            [],
        )
        .execute();

        db.run_sync(insert).unwrap();

        let ids: [i64; 2] = [1, 3];

        let query = Statement::new(
            &["SELECT name FROM users WHERE id IN (", ") ORDER BY id"],
            [ids.iter().map(Encode::encode).collect()],
        )
        .all::<String>();

        assert_eq!(db.run_sync(query).unwrap(), ["john", "jill"]);
    }
}
