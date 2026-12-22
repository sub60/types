use core::marker::PhantomData;

use crate::from_row::{NullableRow, RowDecoder};
use crate::typing::{ColumnSql, HasColumn, Nullability, ReadsColumn, Table};
use crate::{Decode, Encode, FromRow, Map};

type Sql<T, N> = <<T as HasColumn<N>>::Type as Encode>::Sql<'static>;
type Owned<T, N> = <Sql<T, N> as ColumnSql>::Owned;

/// Selects columns from the tables in `S` and builds a value for each row.
#[diagnostic::on_unimplemented(
    message = "the selected fields don't match the table aliases",
    label = "these fields can't be read from `{S}`"
)]
pub trait Projection<S>: MapRow {
    /// Returns the index of the next unused alias after visiting the columns.
    #[doc(hidden)]
    fn columns(
        first: usize,
        visit: &mut dyn FnMut(usize, &'static str),
    ) -> usize;
}

/// Applies a function to the value a projection builds for each row.
pub trait MapRow: RowDecoder {
    fn map<F, U>(self, f: F) -> Map<Self, F>
    where
        F: Fn(Self::Output) -> U,
    {
        Map { inner: self, f }
    }

    /// Reads the projection from a table that an outer join may not find a row
    /// in.
    ///
    /// You can use this to reuse a projection on the nullable side of an outer
    /// join. The projection then reads `None` for a row the join didn't find:
    ///
    /// ```ignore
    /// let referrer = (users::id, users::name).nullable();
    ///
    /// sql!(
    ///     SELECT u.id, {r => referrer}
    ///     FROM users AS u LEFT JOIN users AS r ON r.id = u.referrer
    /// )
    /// ```
    ///
    /// # Quirks
    ///
    /// - the projection has to read at least one column that can't be NULL. The
    ///   row is missing when that column is NULL;
    /// - a column of type [`Any`](crate::Any) that's read as a type without
    ///   NULL counts as one that can't be NULL. If it's NULL anyway, the
    ///   projection reads `None` instead of failing to decode.
    fn nullable(self) -> Nullable<Self> {
        Nullable(self)
    }
}

/// A single column of a table or view.
pub struct Column<T, N, R = Owned<T, N>>(
    #[doc(hidden)] pub PhantomData<fn(T, N) -> R>,
);

/// Reads a projection from a table that an outer join may not find a row in.
#[derive(Clone, Copy)]
pub struct Nullable<P>(P);

impl<T: HasColumn<N>, N, R> Column<T, N, R> {
    /// Decodes the column as `D`.
    pub fn read_as<D: Decode + ReadsColumn<T::Type>>(self) -> Column<T, N, D> {
        Column(PhantomData)
    }
}

impl<T, N, R> Copy for Column<T, N, R> {}

impl<T, N, R> Clone for Column<T, N, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P: RowDecoder> MapRow for P {}

impl<T, N, R: Decode> RowDecoder for Column<T, N, R> {
    type Row = R;
    type Output = R;

    fn read(&self, row: R) -> R {
        row
    }
}

#[diagnostic::do_not_recommend]
impl<T: HasColumn<N>, N, R> Projection<T> for Column<T, N, R>
where
    R: Decode + ReadsColumn<T::Type>,
{
    fn columns(
        first: usize,
        visit: &mut dyn FnMut(usize, &'static str),
    ) -> usize {
        visit(first, T::NAME);
        first + 1
    }
}

impl<P: RowDecoder, F, U> RowDecoder for Map<P, F>
where
    F: Fn(P::Output) -> U,
{
    type Row = P::Row;
    type Output = U;

    fn read(&self, row: Self::Row) -> U {
        (self.f)(self.inner.read(row))
    }
}

#[diagnostic::do_not_recommend]
impl<S, P: Projection<S>, F, U> Projection<S> for Map<P, F>
where
    F: Fn(P::Output) -> U,
{
    fn columns(
        first: usize,
        visit: &mut dyn FnMut(usize, &'static str),
    ) -> usize {
        P::columns(first, visit)
    }
}

impl<P: RowDecoder> RowDecoder for Nullable<P> {
    type Row = NullableRow<P::Row>;
    type Output = Option<P::Output>;

    fn read(&self, NullableRow(row): Self::Row) -> Self::Output {
        row.map(|row| self.0.read(row))
    }
}

#[diagnostic::do_not_recommend]
impl<T: Table, P: Projection<T>> Projection<Option<T>> for Nullable<P> {
    fn columns(
        first: usize,
        visit: &mut dyn FnMut(usize, &'static str),
    ) -> usize {
        // We check this with an assertion because rustc can't prove a bound on
        // the row of an `impl Projection`. A bound would reject every
        // projection that a function returns.
        const {
            assert!(
                !<P::Row as FromRow>::Nullability::CAN_BE_NULL,
                "a nullable projection has to read a column that can't be NULL",
            );
        }

        P::columns(first, visit)
    }
}
