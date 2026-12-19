use core::marker::PhantomData;

use crate::from_row::RowDecoder;
use crate::typing::{ColumnSql, HasColumn, ReadOnly, ReadsColumn};
use crate::{Decode, Encode, Map};

type Sql<T, N> = <<T as HasColumn<N>>::Type as Encode>::Sql<'static>;
type Owned<T, N> = <Sql<T, N> as ColumnSql>::Owned;
type NonNull<T, N> = <Sql<T, N> as ColumnSql>::NonNull;
type Nullable<T, N> = Option<<NonNull<T, N> as ColumnSql>::Owned>;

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
}

/// A single column of a table or view.
pub struct Column<T, N, R = Owned<T, N>>(
    #[doc(hidden)] pub PhantomData<fn(T, N) -> R>,
);

impl<T: HasColumn<N>, N> Column<T, N>
where
    T::Type: 'static,
    Sql<T, N>: ColumnSql,
{
    /// Reads `None` when an outer join finds no matching row.
    pub fn nullable(self) -> Column<Option<T>, N, Nullable<T, N>> {
        Column(PhantomData)
    }
}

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

// We use a single Option because SQL returns NULL for both a missing row and a
// matching row whose column is NULL.
impl<T: HasColumn<N>, N> HasColumn<N> for Option<T>
where
    T::Type: 'static,
    Sql<T, N>: ColumnSql,
{
    const NAME: &'static str = T::NAME;

    type Type = Option<NonNull<T, N>>;
    type Access = ReadOnly;
}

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
