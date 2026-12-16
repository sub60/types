use core::marker::PhantomData;
use core::panic::Location;
use core::{error, fmt};

use crate::params::Params;
use crate::typing::{NoColumns, ReadInto, Unchecked};
use crate::{DecodeError, FromRow, Read, Schema, SqlDialect, Value, Write};

pub struct Statement<'a, S, C, E> {
    raw: RawStatement<'a, S>,
    /// The types of the statement's output columns.
    columns: PhantomData<fn() -> C>,
    /// The statement's effect on the database.
    effect: PhantomData<fn() -> E>,
}

pub struct Query<'a, S, F, E = Read> {
    statement: RawStatement<'a, S>,
    fetch: F,
    effect: PhantomData<fn() -> E>,
}

pub struct RawStatement<'a, S> {
    fragments: &'static [&'static str],
    location: &'static Location<'static>,
    params: Box<dyn Params + 'a>,
    schema: PhantomData<fn() -> S>,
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

impl<'a, S: Schema> Statement<'a, S, Unchecked, Write> {
    /// Creates a statement from the SQL around its parameters and their
    /// values.
    #[track_caller]
    pub fn new<P: Params + 'a>(
        fragments: &'static [&'static str],
        params: P,
    ) -> Self {
        debug_assert_eq!(
            {
                let mut num_params = 0;
                params.counts(&mut |_| num_params += 1);
                num_params + 1
            },
            fragments.len(),
            "a statement has one more fragment than it has parameters",
        );

        Self {
            raw: RawStatement {
                fragments,
                location: Location::caller(),
                params: Box::new(params),
                schema: PhantomData,
            },
            columns: PhantomData,
            effect: PhantomData,
        }
    }

    #[doc(hidden)]
    pub fn with_columns<C>(self, _: C) -> Statement<'a, S, C, Write> {
        Statement { raw: self.raw, columns: PhantomData, effect: PhantomData }
    }
}

impl<'a, S: Schema, C, E> Statement<'a, S, C, E> {
    /// Turns the statement into a query returning every row.
    pub fn all<R: FromRow>(self) -> Query<'a, S, All<R>, E>
    where
        C: ReadInto<R>,
    {
        Query::new(self.raw, All(PhantomData))
    }

    /// Turns the statement into a query expecting no rows.
    pub fn execute(self) -> Query<'a, S, Execute, E>
    where
        C: NoColumns,
    {
        Query::new(self.raw, Execute)
    }

    /// Turns the statement into a query expecting exactly one row.
    pub fn one<R: FromRow>(self) -> Query<'a, S, One<R>, E>
    where
        C: ReadInto<R>,
    {
        Query::new(self.raw, One(PhantomData))
    }

    /// Turns the statement into a query expecting at most one row.
    pub fn optional<R: FromRow>(self) -> Query<'a, S, Optional<R>, E>
    where
        C: ReadInto<R>,
    {
        Query::new(self.raw, Optional(PhantomData))
    }

    #[doc(hidden)]
    pub fn read_only(self) -> Statement<'a, S, C, Read> {
        Statement { raw: self.raw, columns: PhantomData, effect: PhantomData }
    }
}

impl<'a, S, F, E> Query<'a, S, F, E> {
    pub(crate) fn into_parts(self) -> (RawStatement<'a, S>, F) {
        (self.statement, self.fetch)
    }

    fn new(statement: RawStatement<'a, S>, fetch: F) -> Self {
        Self { statement, fetch, effect: PhantomData }
    }
}

impl<S: Schema> RawStatement<'_, S> {
    #[cfg_attr(
        not(any(feature = "d1", feature = "sqlite-in-memory")),
        expect(dead_code)
    )]
    pub(crate) fn encode_params<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        self.params.encode(f);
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
    pub(crate) fn to_sql(&self) -> String {
        let (first, rest) = self
            .fragments
            .split_first()
            .expect("a statement has at least one fragment");

        let mut sql = String::from(*first);

        let mut fragments = rest.iter();

        let mut index = 0;

        self.params.counts(&mut |count| {
            for position in 0..count {
                if position > 0 {
                    sql.push_str(", ");
                }
                S::Dialect::push_placeholder(&mut sql, index);
                index += 1;
            }
            sql.push_str(
                fragments
                    .next()
                    .expect("each parameter has a fragment after it"),
            );
        });

        sql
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

#[cfg(all(test, feature = "sqlite-in-memory"))]
mod tests {
    use super::*;
    use crate::Schema;
    use crate::params::{List, Single};
    use crate::sqlite::{InMemorySqlite, InMemorySqliteError, Sqlite};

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
            (Single(1i64), (Single("john"), ())),
        )
        .execute();

        db.run_sync(insert).unwrap();

        let query = Statement::new(
            &["SELECT id, name FROM users WHERE id = ", ""],
            (Single(1i64), ()),
        )
        .one::<(i64, String)>();

        assert_eq!(db.run_sync(query).unwrap(), (1, "john".to_owned()));
    }

    #[test]
    fn one_rejects_no_rows() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let query = Statement::new(&["SELECT id FROM users"], ()).one::<i64>();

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
            Statement::new(&["SELECT id FROM users"], ()).optional::<i64>();

        assert_eq!(db.run_sync(query).unwrap(), None);
    }

    #[test]
    fn optional_rejects_two_rows() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john'), (2, 'jack')"],
            (),
        )
        .execute();

        db.run_sync(insert).unwrap();

        let query =
            Statement::new(&["SELECT id FROM users"], ()).optional::<i64>();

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
            (),
        )
        .execute();

        db.run_sync(insert).unwrap();

        let query = Statement::new(&["SELECT name FROM users ORDER BY id"], ())
            .all::<String>();

        assert_eq!(db.run_sync(query).unwrap(), ["john", "jack"]);
    }

    #[test]
    fn list_param_binds_each_value() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john'), (2, 'jack'), \
               (3, 'jill')"],
            (),
        )
        .execute();

        db.run_sync(insert).unwrap();

        let ids: [i64; 2] = [1, 3];

        let query = Statement::new(
            &["SELECT name FROM users WHERE id IN (", ") ORDER BY id"],
            (ids.iter().collect::<List<_>>(), ()),
        )
        .all::<String>();

        assert_eq!(db.run_sync(query).unwrap(), ["john", "jill"]);
    }
}
