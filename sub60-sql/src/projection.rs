use core::marker::PhantomData;

use crate::from_row::RowDecoder;
use crate::typing::{ColumnSql, HasColumn, ReadOnly, ReadsColumn};
use crate::{Decode, Encode, Map};

type Sql<T, N> = <<T as HasColumn<N>>::Type as Encode>::Sql<'static>;
type Owned<T, N> = <Sql<T, N> as ColumnSql>::Owned;
type NonNull<T, N> = <Sql<T, N> as ColumnSql>::NonNull;
type Nullable<T, N> = Option<<NonNull<T, N> as ColumnSql>::Owned>;

/// Specifies which columns to select and how to build a value from each row.
pub trait Projection: RowDecoder {
    /// The table or tuple of tables the projection reads from.
    type Source;

    /// Transforms each decoded row.
    fn map<F, U>(self, f: F) -> Map<Self, F>
    where
        F: Fn(Self::Output) -> U,
    {
        Map { inner: self, f }
    }

    /// Returns the index of the next unused alias after visiting the columns.
    #[doc(hidden)]
    fn columns(
        first: usize,
        visit: &mut dyn FnMut(usize, &'static str),
    ) -> usize;
}

/// A single column of a table or view.
pub struct Column<T, N, R = Owned<T, N>>(
    #[doc(hidden)] pub PhantomData<fn(T, N) -> R>,
);

pub struct PerAlias<P>(P);

/// Matches projections to table aliases by position.
///
/// On its own, `(users::name, users::name)` reads the same name twice. With
/// `per_alias` you can read both `u.name` (the user) and `r.name` (their
/// referrer).
///
/// ```ignore
/// let names = per_alias((users::name, users::name));
///
/// sql!(
///     SELECT {(u, r) => names}
///     FROM users AS u JOIN users AS r ON r.id = u.referrer
/// ).all()
/// ```
pub fn per_alias<P>(fields: P) -> PerAlias<P> {
    PerAlias(fields)
}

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

impl<T: HasColumn<N>, N, R> Projection for Column<T, N, R>
where
    R: Decode + ReadsColumn<T::Type>,
{
    type Source = T;

    fn columns(
        first: usize,
        visit: &mut dyn FnMut(usize, &'static str),
    ) -> usize {
        visit(first, T::NAME);
        first + 1
    }
}

impl<P: RowDecoder> RowDecoder for PerAlias<P> {
    type Row = P::Row;
    type Output = P::Output;

    fn read(&self, row: Self::Row) -> Self::Output {
        self.0.read(row)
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

impl<P: Projection, F, U> Projection for Map<P, F>
where
    F: Fn(P::Output) -> U,
{
    type Source = P::Source;

    fn columns(
        first: usize,
        visit: &mut dyn FnMut(usize, &'static str),
    ) -> usize {
        P::columns(first, visit)
    }
}
