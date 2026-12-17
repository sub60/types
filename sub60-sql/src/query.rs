use core::marker::PhantomData;
use core::panic::Location;
use core::{error, fmt};

use crate::params::{Param, ParamSql, Params};
use crate::typing::{NoColumns, ReadInto, Unchecked};
use crate::{
    Batch,
    DecodeError,
    Effect,
    Either,
    FromRow,
    Read,
    Schema,
    SqlDialect,
    Value,
    Write,
};

pub(crate) type BoxedStatement<'s, S> = RawStatement<S, Box<dyn Params + 's>>;

pub struct Statement<S, C, E, P> {
    raw: RawStatement<S, P>,
    /// The types of the statement's output columns.
    columns: PhantomData<fn() -> C>,
    /// The statement's effect on the database.
    effect: PhantomData<fn() -> E>,
}

pub struct Fetched<S, F, E, P> {
    statement: RawStatement<S, P>,
    fetch: F,
    effect: PhantomData<fn() -> E>,
}

pub struct RawStatement<S, P> {
    fragments: &'static [&'static str],
    location: &'static Location<'static>,
    params: P,
    schema: PhantomData<fn() -> S>,
}

/// A trait for batches made of a single statement.
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't a single statement with effect `{E}`"
)]
pub trait Query<E: Effect = Read>: Batch<Effect = E> {
    /// The tuple of the types of the statement's columns.
    type Columns;

    #[doc(hidden)]
    type Params: Params;

    #[doc(hidden)]
    fn into_raw(self) -> RawStatement<Self::Schema, Self::Params>;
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

impl<S: Schema, P: Params> Statement<S, Unchecked, Write, P> {
    /// Creates a statement from the SQL around its parameters and their
    /// values.
    #[track_caller]
    pub fn new(fragments: &'static [&'static str], params: P) -> Self {
        debug_assert_eq!(
            {
                let mut num_params = 0;
                params.each(&mut |_| num_params += 1);
                num_params + 1
            },
            fragments.len(),
            "a statement has one more fragment than it has parameters",
        );

        Self {
            raw: RawStatement {
                fragments,
                location: Location::caller(),
                params,
                schema: PhantomData,
            },
            columns: PhantomData,
            effect: PhantomData,
        }
    }

    #[doc(hidden)]
    pub fn with_columns<C>(self, _: C) -> Statement<S, C, Write, P> {
        Statement { raw: self.raw, columns: PhantomData, effect: PhantomData }
    }
}

impl<S: Schema, C, E, P> Statement<S, C, E, P> {
    /// Turns the statement into a query returning every row.
    pub fn all<R: FromRow>(self) -> Fetched<S, All<R>, E, P>
    where
        C: ReadInto<R>,
    {
        Fetched::new(self.raw, All(PhantomData))
    }

    /// Turns the statement into a query expecting no rows.
    pub fn execute(self) -> Fetched<S, Execute, E, P>
    where
        C: NoColumns,
    {
        Fetched::new(self.raw, Execute)
    }

    /// Turns the statement into a query expecting exactly one row.
    pub fn one<R: FromRow>(self) -> Fetched<S, One<R>, E, P>
    where
        C: ReadInto<R>,
    {
        Fetched::new(self.raw, One(PhantomData))
    }

    /// Turns the statement into a query expecting at most one row.
    pub fn optional<R: FromRow>(self) -> Fetched<S, Optional<R>, E, P>
    where
        C: ReadInto<R>,
    {
        Fetched::new(self.raw, Optional(PhantomData))
    }

    #[doc(hidden)]
    pub fn read_only(self) -> Statement<S, C, Read, P> {
        Statement { raw: self.raw, columns: PhantomData, effect: PhantomData }
    }
}

impl<S, F, E, P> Fetched<S, F, E, P> {
    pub(crate) fn into_parts(self) -> (RawStatement<S, P>, F) {
        (self.statement, self.fetch)
    }

    fn new(statement: RawStatement<S, P>, fetch: F) -> Self {
        Self { statement, fetch, effect: PhantomData }
    }
}

impl<S, P> RawStatement<S, P> {
    fn map_params<Q>(self, f: impl FnOnce(P) -> Q) -> RawStatement<S, Q> {
        RawStatement {
            fragments: self.fragments,
            location: self.location,
            params: f(self.params),
            schema: PhantomData,
        }
    }
}

impl<S, P: Params> RawStatement<S, P> {
    /// Boxes the statement's parameters because the statements of a batch
    /// share one type.
    pub(crate) fn erase<'s>(self) -> BoxedStatement<'s, S>
    where
        P: 's,
    {
        RawStatement {
            fragments: self.fragments,
            location: self.location,
            params: Box::new(self.params),
            schema: PhantomData,
        }
    }
}

impl<S: Schema, P: Params> RawStatement<S, P> {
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
        let mut sql = String::new();
        push_sql::<S::Dialect>(&mut sql, self.fragments, &self.params, &mut 0);
        sql
    }
}

impl<E, L, R> Query<E> for Either<L, R>
where
    E: Effect,
    L: Query<E>,
    R: Query<E, Output = L::Output, Schema = L::Schema, Columns = L::Columns>,
{
    type Columns = L::Columns;
    type Params = Either<L::Params, R::Params>;

    fn into_raw(self) -> RawStatement<L::Schema, Self::Params> {
        match self {
            Self::Left(left) => left.into_raw().map_params(Either::Left),
            Self::Right(right) => right.into_raw().map_params(Either::Right),
        }
    }
}

impl<S, F, E, P> Query<E> for Fetched<S, F, E, P>
where
    S: Schema,
    F: Fetch,
    E: Effect,
    P: Params,
{
    type Columns = <F::Row as FromRow>::Columns;
    type Params = P;

    fn into_raw(self) -> RawStatement<S, P> {
        self.statement
    }
}

impl<S, P: Params> Param for RawStatement<S, P> {
    fn sql(&self) -> ParamSql<'_> {
        ParamSql::Statement { fragments: self.fragments, params: &self.params }
    }

    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        self.params.encode(f);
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

/// Pushes the SQL of a statement's fragments and parameters onto `sql`.
///
/// The placeholders are numbered by counting up from `index`. A nested
/// statement keeps counting from where the statement around it left off.
#[cfg_attr(
    not(any(feature = "d1", feature = "sqlite-in-memory")),
    expect(dead_code)
)]
fn push_sql<D: SqlDialect>(
    sql: &mut String,
    fragments: &[&str],
    params: &dyn Params,
    index: &mut usize,
) {
    let (first, rest) =
        fragments.split_first().expect("a statement has at least one fragment");

    sql.push_str(first);

    let mut fragments = rest.iter();

    params.each(&mut |param| {
        match param.sql() {
            ParamSql::Placeholders(count) => {
                for position in 0..count {
                    if position > 0 {
                        sql.push_str(", ");
                    }
                    D::push_placeholder(sql, *index);
                    *index += 1;
                }
            },
            ParamSql::Statement {
                fragments: statement_fragments,
                params: statement_params,
            } => {
                push_sql::<D>(
                    sql,
                    statement_fragments,
                    statement_params,
                    index,
                );
            },
        }
        sql.push_str(
            fragments.next().expect("each parameter has a fragment after it"),
        );
    });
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

    #[test]
    fn either_of_two_queries_binds_the_query_it_holds() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john'), (2, 'jack')"],
            (),
        )
        .execute();

        db.run_sync(insert).unwrap();

        let count = |name: Option<&'static str>| {
            let users = match name {
                Some(name) => Either::Left(
                    Statement::<Users, _, _, _>::new(
                        &["SELECT id FROM users WHERE name = ", ""],
                        (Single(name), ()),
                    )
                    .all::<i64>(),
                ),
                None => Either::Right(
                    Statement::<Users, _, _, _>::new(
                        &["SELECT id FROM users"],
                        (),
                    )
                    .all::<i64>(),
                ),
            };

            Statement::new(
                &["WITH picked (id) AS (", ") SELECT count(*) FROM picked"],
                (users.into_raw(), ()),
            )
            .one::<i64>()
        };

        assert_eq!(db.run_sync(count(Some("john"))).unwrap(), 1);
        assert_eq!(db.run_sync(count(None)).unwrap(), 2);
    }
}
