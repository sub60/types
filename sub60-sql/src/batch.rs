use core::marker::PhantomData;
use core::{iter, option};

use crate::params::Params;
use crate::query::{BoxedStatement, Fetched};
use crate::{Fetch, FetchError, Row, Schema, ValueRef};

/// A trait for queries that run together in one transaction.
pub trait Batch {
    type Output;

    type Schema: Schema;

    /// The batch's effect on the database, either [`Read`] or [`Write`].
    type Effect: Effect;

    type Statements<'s>: Iterator<Item = BoxedStatement<'s, Self::Schema>>
    where
        Self: 's;

    type Decoder: Decoder<Output = Self::Output>;

    /// Splits the batch into its statements and the decoder of their result
    /// sets.
    fn split<'s>(self) -> (Self::Statements<'s>, Self::Decoder)
    where
        Self: 's;

    /// Applies `f` once to the result of the whole batch.
    fn map<T, F: FnOnce(Self::Output) -> T>(self, f: F) -> Map<Self, F>
    where
        Self: Sized,
    {
        Map { inner: self, f }
    }
}

/// A trait for the effects that a [`Batch`] can have on the database.
pub trait Effect {
    /// The effect of two batches run together, one with this effect and one
    /// with effect `E`.
    type And<E: Effect>: Effect;
}

/// The [`Effect`] of a batch that only reads.
pub enum Read {}

/// The [`Effect`] of a batch that can write.
pub enum Write {}

/// A trait for building a batch's output from the result sets of its
/// statements.
pub trait Decoder {
    type Output;

    fn decode<R: ResultSets>(
        self,
        result_sets: &mut R,
    ) -> Result<Self::Output, R::Error>;
}

/// A trait for the result sets of a batch's statements.
pub trait ResultSets {
    type Rows<'r>: Rows<Error = Self::Error>
    where
        Self: 'r;

    type Error: From<FetchError>;

    /// Returns the rows of the next statement.
    fn next(&mut self) -> Result<Self::Rows<'_>, Self::Error>;
}

/// A trait for lending iterators over the rows of a result set.
pub trait Rows {
    type Row<'r>: Iterator<Item = ValueRef<'r>>
    where
        Self: 'r;

    type Error;

    /// Returns the next row, or `None` if there are no more rows.
    fn next(&mut self) -> Option<Result<Self::Row<'_>, Self::Error>>;
}

/// One of two [batches](Batch) or [queries](crate::Query) with the same output.
pub enum Either<L, R> {
    Left(L),
    Right(R),
}

/// Applies a function to the output of a projection or a batch.
#[derive(Clone, Copy)]
pub struct Map<I, F> {
    pub(crate) inner: I,
    pub(crate) f: F,
}

/// A [`Batch`] without statements that outputs the value it's created with.
pub struct Ready<S, T> {
    output: T,
    schema: PhantomData<fn() -> S>,
}

impl<S, T> Ready<S, T> {
    pub fn new(output: T) -> Self {
        Self { output, schema: PhantomData }
    }
}

impl<L, R> Iterator for Either<L, R>
where
    L: Iterator,
    R: Iterator<Item = L::Item>,
{
    type Item = L::Item;

    fn next(&mut self) -> Option<L::Item> {
        match self {
            Self::Left(left) => left.next(),
            Self::Right(right) => right.next(),
        }
    }
}

impl Effect for Read {
    type And<E: Effect> = E;
}

impl Effect for Write {
    type And<E: Effect> = Self;
}

impl<L, R> Batch for Either<L, R>
where
    L: Batch,
    R: Batch<Output = L::Output, Schema = L::Schema, Effect = L::Effect>,
{
    type Output = L::Output;
    type Schema = L::Schema;
    type Effect = L::Effect;
    type Statements<'s>
        = Either<L::Statements<'s>, R::Statements<'s>>
    where
        Self: 's;
    type Decoder = Either<L::Decoder, R::Decoder>;

    fn split<'s>(self) -> (Self::Statements<'s>, Self::Decoder)
    where
        Self: 's,
    {
        match self {
            Self::Left(left) => {
                let (statements, decoder) = left.split();
                (Either::Left(statements), Either::Left(decoder))
            },
            Self::Right(right) => {
                let (statements, decoder) = right.split();
                (Either::Right(statements), Either::Right(decoder))
            },
        }
    }
}

impl<S: Schema, F: Fetch, E: Effect, P: Params> Batch for Fetched<S, F, E, P> {
    type Output = F::Output;
    type Schema = S;
    type Effect = E;
    type Statements<'s>
        = iter::Once<BoxedStatement<'s, S>>
    where
        Self: 's;
    type Decoder = F;

    fn split<'s>(self) -> (Self::Statements<'s>, Self::Decoder)
    where
        Self: 's,
    {
        let (statement, fetch) = self.into_parts();
        (iter::once(statement.erase()), fetch)
    }
}

impl<B: Batch, T, F: FnOnce(B::Output) -> T> Batch for Map<B, F> {
    type Output = T;
    type Schema = B::Schema;
    type Effect = B::Effect;
    type Statements<'s>
        = B::Statements<'s>
    where
        Self: 's;
    type Decoder = Map<B::Decoder, F>;

    fn split<'s>(self) -> (Self::Statements<'s>, Self::Decoder)
    where
        Self: 's,
    {
        let (statements, decoder) = self.inner.split();
        (statements, Map { inner: decoder, f: self.f })
    }
}

impl<B: Batch> Batch for Option<B> {
    type Output = Option<B::Output>;
    type Schema = B::Schema;
    type Effect = B::Effect;
    type Statements<'s>
        = iter::Flatten<option::IntoIter<B::Statements<'s>>>
    where
        Self: 's;
    type Decoder = Option<B::Decoder>;

    fn split<'s>(self) -> (Self::Statements<'s>, Self::Decoder)
    where
        Self: 's,
    {
        let (statements, decoder) = self.map(Batch::split).unzip();
        (statements.into_iter().flatten(), decoder)
    }
}

impl<S: Schema, T> Batch for Ready<S, T> {
    type Output = T;
    type Schema = S;
    type Effect = Read;
    type Statements<'s>
        = iter::Empty<BoxedStatement<'s, S>>
    where
        Self: 's;
    type Decoder = Self;

    fn split<'s>(self) -> (Self::Statements<'s>, Self)
    where
        Self: 's,
    {
        (iter::empty(), self)
    }
}

impl<L, R> Decoder for Either<L, R>
where
    L: Decoder,
    R: Decoder<Output = L::Output>,
{
    type Output = L::Output;

    fn decode<S: ResultSets>(
        self,
        result_sets: &mut S,
    ) -> Result<Self::Output, S::Error> {
        match self {
            Self::Left(left) => left.decode(result_sets),
            Self::Right(right) => right.decode(result_sets),
        }
    }
}

impl<F: Fetch> Decoder for F {
    type Output = F::Output;

    fn decode<R: ResultSets>(
        self,
        result_sets: &mut R,
    ) -> Result<Self::Output, R::Error> {
        let mut rows = result_sets.next()?;

        let mut index = 0;

        self.fetch(iter::from_fn(|| {
            let values = match rows.next()? {
                Ok(values) => values,
                Err(error) => return Some(Err(error)),
            };

            let row = Row::decode::<F::Row>(values)
                .map_err(|error| FetchError::DecodeRow { index, error }.into());

            index += 1;

            Some(row)
        }))
    }
}

impl<D: Decoder> Decoder for Option<D> {
    type Output = Option<D::Output>;

    fn decode<R: ResultSets>(
        self,
        result_sets: &mut R,
    ) -> Result<Self::Output, R::Error> {
        self.map(|decoder| decoder.decode(result_sets)).transpose()
    }
}

impl<D: Decoder, T, F: FnOnce(D::Output) -> T> Decoder for Map<D, F> {
    type Output = T;

    fn decode<R: ResultSets>(self, result_sets: &mut R) -> Result<T, R::Error> {
        self.inner.decode(result_sets).map(self.f)
    }
}

impl<S, T> Decoder for Ready<S, T> {
    type Output = T;

    fn decode<R: ResultSets>(self, _: &mut R) -> Result<T, R::Error> {
        Ok(self.output)
    }
}

macro_rules! chain_type {
    ($I:ty) => { $I };
    ($I:ty, $($rest:ty),+) => { iter::Chain<$I, chain_type!($($rest),+)> };
}

macro_rules! chain {
    ($iter:expr) => { $iter };
    ($iter:expr, $($rest:expr),+) => { $iter.chain(chain!($($rest),+)) };
}

macro_rules! and_type {
    ($E:ty) => { $E };
    ($E:ty, $($rest:ty),+) => { <$E as Effect>::And<and_type!($($rest),+)> };
}

macro_rules! impl_batch_for_tuple {
    ($First:ident $(, $Rest:ident)+) => {
        impl<$First, $($Rest),+> Batch for ($First, $($Rest,)+)
        where
            $First: Batch,
            $($Rest: Batch<Schema = $First::Schema>,)+
        {
            type Output = ($First::Output, $($Rest::Output,)+);
            type Schema = $First::Schema;
            type Effect = and_type!($First::Effect, $($Rest::Effect),+);
            type Statements<'s>
                = chain_type!($First::Statements<'s>, $($Rest::Statements<'s>),+)
            where
                Self: 's;
            type Decoder = ($First::Decoder, $($Rest::Decoder,)+);

            fn split<'s>(self) -> (Self::Statements<'s>, Self::Decoder)
            where
                Self: 's,
            {
                #[expect(non_snake_case)]
                let ($First, $($Rest,)+) = self;
                #[expect(non_snake_case)]
                let $First = $First.split();
                $(
                    #[expect(non_snake_case)]
                    let $Rest = $Rest.split();
                )+
                (
                    chain!($First.0, $($Rest.0),+),
                    ($First.1, $($Rest.1,)+),
                )
            }
        }

        impl_decoder_for_tuple!($First, $($Rest),+);
    };
}

macro_rules! impl_decoder_for_tuple {
    ($($B:ident),+) => {
        impl<$($B: Decoder),+> Decoder for ($($B,)+) {
            type Output = ($($B::Output,)+);

            fn decode<R: ResultSets>(
                self,
                result_sets: &mut R,
            ) -> Result<Self::Output, R::Error> {
                #[expect(non_snake_case)]
                let ($($B,)+) = self;
                Ok(($($B.decode(result_sets)?,)+))
            }
        }
    };
}

impl_batch_for_tuple!(A, B);
impl_batch_for_tuple!(A, B, C);
impl_batch_for_tuple!(A, B, C, D);
impl_batch_for_tuple!(A, B, C, D, E);
impl_batch_for_tuple!(A, B, C, D, E, F);
impl_batch_for_tuple!(A, B, C, D, E, F, G);
impl_batch_for_tuple!(A, B, C, D, E, F, G, H);

#[cfg(all(test, feature = "sqlite-in-memory"))]
mod tests {
    use super::*;
    use crate::sqlite::{InMemorySqlite, InMemorySqliteError, Sqlite};
    use crate::{Execute, Schema, Statement};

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
    fn batch_returns_outputs_in_order() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john')"],
            (),
        )
        .execute();

        let select =
            Statement::new(&["SELECT name FROM users"], ()).one::<String>();

        assert_eq!(
            db.run_sync((insert, select)).unwrap(),
            ((), "john".to_owned()),
        );
    }

    #[test]
    fn optional_batch_runs_only_if_it_is_some() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert_john = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john')"],
            (),
        )
        .execute();

        let insert_mike: Option<Fetched<Users, Execute, Write, ()>> = None;

        let names =
            Statement::new(&["SELECT name FROM users"], ()).all::<String>();

        assert_eq!(
            db.run_sync((Some(insert_john), insert_mike, names)).unwrap(),
            (Some(()), None, vec!["john".to_owned()]),
        );
    }

    #[test]
    fn batch_rolls_back_on_error() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let valid = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john')"],
            (),
        )
        .execute();

        let invalid = Statement::new(
            &["INSERT INTO users (id, name) VALUES (2, NULL)"],
            (),
        )
        .execute();

        let error = db.run_sync((valid, invalid)).unwrap_err();

        assert!(matches!(error, InMemorySqliteError::Sqlite(_)), "{error:?}");

        let query =
            Statement::new(&["SELECT id FROM users"], ()).optional::<i64>();

        assert_eq!(db.run_sync(query).unwrap(), None);
    }

    #[test]
    fn map_transforms_the_output() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let query = Statement::new(&["SELECT id FROM users"], ())
            .optional::<i64>()
            .map(|id| id.is_some());

        assert!(!db.run_sync(query).unwrap());
    }

    #[test]
    fn either_runs_the_batch_it_holds() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john')"],
            (),
        )
        .execute();

        db.run_sync(insert).unwrap();

        let name = |in_upper_case: bool| {
            if in_upper_case {
                Either::Left(
                    Statement::new(&["SELECT upper(name) FROM users"], ())
                        .one::<String>(),
                )
            } else {
                Either::Right(
                    Statement::new(&["SELECT name FROM users"], ())
                        .one::<String>(),
                )
            }
        };

        assert_eq!(db.run_sync(name(true)).unwrap(), "JOHN");
        assert_eq!(db.run_sync(name(false)).unwrap(), "john");
    }

    #[test]
    fn ready_outputs_its_value_next_to_a_query() {
        let db = InMemorySqlite::new::<Users>(SCHEMA);

        let names =
            Statement::new(&["SELECT name FROM users"], ()).all::<String>();

        assert_eq!(db.run_sync(Ready::new("john")).unwrap(), "john");
        assert_eq!(
            db.run_sync((Ready::new("john"), names)).unwrap(),
            ("john", Vec::new()),
        );
    }
}
