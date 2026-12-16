use core::marker::PhantomData;

use crate::query::RawStatement;
use crate::{
    Decode,
    DecodeError,
    Encode,
    FromRow,
    Query,
    Schema,
    SqlType,
    Statement,
    Value,
    ValueRef,
    Write,
};

/// The SQL type of a column whose values can have any type.
pub enum Any {}

/// A trait for schemas with a table `T`.
pub trait HasTable<T> {
    type Table;
}

/// A trait for tables with a column `C`.
pub trait HasColumn<C> {
    type Type: Encode + ?Sized;

    /// Whether statements can write the column: [`ReadWrite`] or [`ReadOnly`].
    type Access;
}

/// The access to a column that statements can write.
pub enum ReadWrite {}

/// The access to a column that statements can only read, like a generated
/// column.
pub enum ReadOnly {}

/// A trait for tables with a column at the zero-based position `N`.
pub trait ColumnAt<const N: usize> {
    type Type: Encode + ?Sized;
}

/// A trait for tables with `N` columns.
#[diagnostic::on_unimplemented(
    message = "`{Self}` doesn't have {N} columns",
    label = "the `INSERT` gives {N} values here"
)]
pub trait HasColumns<const N: usize> {
    type Table: ?Sized;
}

/// A trait for dialects with a function `F` that takes arguments of the types
/// in the list `A`.
pub trait HasFunction<F, A> {
    type Output: Encode + ?Sized;
}

/// A trait for the SQL types that columns have.
pub trait ColumnSql {
    /// The class of this type's values among `Numeric`, `Text` and `Blob`.
    type Class;

    /// `U` if this type doesn't allow NULL, and `U` with NULL if it does
    /// (e.g. `Option<i64>` for both `i64` and `Option<i64>`).
    type Like<U: ColumnSql + Encode>: ColumnSql + Encode;

    /// This type without NULL.
    type NonNull: ColumnSql + Encode;

    /// The type that owns a value of this SQL type (e.g. `String` for
    /// `&str`).
    type Owned;
}

pub struct Char<const C: char>;

pub trait CheckType {
    fn check_type<'a, 'e, T>(&'a self, _: PhantomData<T>) -> &'a Self
    where
        T: Encode + ?Sized + 'e,
        Self: Encode<Sql<'a>: Fits<T::Sql<'e>>>,
    {
        self
    }
}

/// A trait for the types of values that fit where a `T` is expected.
#[diagnostic::on_unimplemented(
    message = "a value encoded as `{Self}` can't be bound where `{T}` is \
               expected",
    label = "expected a value encoded as `{T}`"
)]
pub trait Fits<T> {}

/// The list with no types.
pub struct Nil;

/// The list made of the type `H` followed by the types of the list `T`.
pub struct Cons<H: ?Sized, T>(pub PhantomData<H>, pub T);

/// The unknown columns of a statement built with `Statement::new`.
pub struct Unchecked;

/// A trait for the lists of the types that a statement's columns are read
/// into.
pub trait Columns {
    /// The type of a row with these columns.
    type Row: FromRow;
}

/// A trait for the tuples of `N` types.
#[diagnostic::on_unimplemented(
    message = "the bound query's `Columns` are `{Self}`, not a tuple of {N}",
    label = "the CTE names {N}"
)]
pub trait TupleOf<const N: usize> {
    /// The list of the tuple's types.
    type List;
}

/// The class of numbers and booleans.
//
// TODO: SQLite stores booleans as integers. Other dialects don't compare
// booleans with numbers.
pub enum Numeric {}

/// The class of text.
pub enum Text {}

/// The class of blobs.
pub enum Blob {}

/// The class of the values of [`Any`].
pub enum Untyped {}

/// A trait for the classes of values with a known SQL type.
pub trait Typed {}

/// A trait for the classes whose values can be compared with values of class
/// `C`.
pub trait SameClass<C> {}

/// A trait for the SQL types that fit where a `T` is expected, given that their
/// classes are `C` and `D`.
pub trait FitsAs<C, D, T: ?Sized> {}

/// A trait for the types that a column can be read into without writing its
/// type.
#[diagnostic::on_unimplemented(
    message = "this column has no SQL type",
    label = "write the type to read it into after it, like `{{: String}}`"
)]
pub trait Readable {}

/// A trait for the types whose values can be compared with values of type
/// `T`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` and `{T}` have different SQL types",
    label = "this can't be compared with a `{T}`"
)]
pub trait Comparable<T: ?Sized> {}

/// A trait for the SQL types of numbers that arithmetic combines with numbers
/// of SQL type `T`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` and `{T}` aren't both numbers",
    label = "arithmetic needs two numbers"
)]
pub trait Arithmetic<T> {
    /// The SQL type of the result.
    type Output: ColumnSql + Encode;
}

/// A trait for the SQL types equal to `T`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` and `{T}` have different SQL types",
    label = "the branches return values of different types"
)]
pub trait SameAs<T: ?Sized> {}

/// A trait for the columns of statements whose rows can be read into `R`.
#[diagnostic::on_unimplemented(
    message = "the statement returns no columns",
    label = "run it with `.execute()`"
)]
pub trait ReadInto<R> {}

/// A trait for the columns of statements that `.execute()` can run.
#[diagnostic::on_unimplemented(
    message = "the statement returns columns",
    label = "read them with `.one()`, `.optional()` or `.all()`"
)]
pub trait NoColumns {}

/// A trait for the types that a column of type `C` can be read into.
#[diagnostic::on_unimplemented(
    message = "a column of type `{C}` can't be read into `{Self}`",
    label = "this type doesn't match the column's"
)]
pub trait ReadsColumn<C: ?Sized> {}

#[expect(clippy::type_complexity)]
pub fn arithmetic_of<'a, L, R>(
    _: PhantomData<L>,
    _: PhantomData<R>,
) -> PhantomData<
    <L::Sql<'a> as ColumnSql>::Like<
        <R::Sql<'a> as ColumnSql>::Like<
            <<L::Sql<'a> as ColumnSql>::NonNull as Arithmetic<
                <R::Sql<'a> as ColumnSql>::NonNull,
            >>::Output,
        >,
    >,
>
where
    L: Encode + ?Sized + 'a,
    R: Encode + ?Sized + 'a,
    L::Sql<'a>: ColumnSql,
    R::Sql<'a>: ColumnSql,
    <L::Sql<'a> as ColumnSql>::NonNull:
        Arithmetic<<R::Sql<'a> as ColumnSql>::NonNull>,
{
    PhantomData
}

pub fn column_at<T: ColumnAt<N>, const N: usize>(
    _: PhantomData<T>,
) -> PhantomData<T::Type> {
    PhantomData
}

pub fn columns_of<T: TupleOf<N, List = L>, L, const N: usize>(
    _: &L,
    _: PhantomData<T>,
) {
}

pub fn with_columns<T: HasColumns<N>, const N: usize>(
    _: PhantomData<T>,
) -> PhantomData<T::Table> {
    PhantomData
}

pub fn cast_to<'a, T, A>(
    _: PhantomData<A>,
) -> PhantomData<<A::Sql<'a> as ColumnSql>::Like<T>>
where
    T: ColumnSql + Encode,
    A: Encode + ?Sized + 'a,
    A::Sql<'a>: ColumnSql,
{
    PhantomData
}

pub fn compare<L: Comparable<R> + ?Sized, R: ?Sized>(
    _: PhantomData<L>,
    _: PhantomData<R>,
) {
}

#[expect(clippy::type_complexity)]
pub fn concatenation_of<'a, L, R>(
    _: PhantomData<L>,
    _: PhantomData<R>,
) -> PhantomData<
    <L::Sql<'a> as ColumnSql>::Like<
        <R::Sql<'a> as ColumnSql>::Like<&'static str>,
    >,
>
where
    L: Encode + ?Sized + 'a,
    R: Encode + ?Sized + 'a,
    L::Sql<'a>: ColumnSql,
    R::Sql<'a>: ColumnSql,
{
    PhantomData
}

#[expect(clippy::type_complexity)]
pub fn condition_of<'a, L, R>(
    _: PhantomData<L>,
    _: PhantomData<R>,
) -> PhantomData<
    <L::Sql<'a> as ColumnSql>::Like<<R::Sql<'a> as ColumnSql>::Like<bool>>,
>
where
    L: Encode + ?Sized + 'a,
    R: Encode + ?Sized + 'a,
    L::Sql<'a>: ColumnSql,
    R::Sql<'a>: ColumnSql,
{
    PhantomData
}

pub fn dialect_of<S: Schema>(_: PhantomData<S>) -> PhantomData<S::Dialect> {
    PhantomData
}

#[expect(clippy::type_complexity)]
pub fn either_of<'a, L, R>(
    _: PhantomData<L>,
    _: PhantomData<R>,
) -> PhantomData<
    <L::Sql<'a> as ColumnSql>::Like<
        <R::Sql<'a> as ColumnSql>::Like<<L::Sql<'a> as ColumnSql>::NonNull>,
    >,
>
where
    L: Encode + ?Sized + 'a,
    R: Encode + ?Sized + 'a,
    L::Sql<'a>: ColumnSql,
    R::Sql<'a>: ColumnSql,
    <L::Sql<'a> as ColumnSql>::NonNull:
        SameAs<<R::Sql<'a> as ColumnSql>::NonNull>,
{
    PhantomData
}

pub fn in_schema<S, P>(
    _: PhantomData<S>,
    statement: Statement<S, Unchecked, Write, P>,
) -> Statement<S, Unchecked, Write, P> {
    statement
}

pub fn optional_of<'a, T>(
    _: PhantomData<T>,
) -> PhantomData<Option<<T::Sql<'a> as ColumnSql>::NonNull>>
where
    T: Encode + ?Sized + 'a,
    T::Sql<'a>: ColumnSql,
{
    PhantomData
}

pub fn owned_of<'a, C>(
    _: PhantomData<C>,
) -> PhantomData<<C::Sql<'a> as ColumnSql>::Owned>
where
    C: Encode + ?Sized + 'a,
    C::Sql<'a>: ColumnSql,
    <C::Sql<'a> as ColumnSql>::Owned: Readable,
{
    PhantomData
}

// TODO: A division by zero is NULL in SQLite and an error in other databases.
// The dialect should give the quotient's type.
#[expect(clippy::type_complexity)]
pub fn quotient_of<'a, L, R>(
    _: PhantomData<L>,
    _: PhantomData<R>,
) -> PhantomData<
    Option<
        <<L::Sql<'a> as ColumnSql>::NonNull as Arithmetic<
            <R::Sql<'a> as ColumnSql>::NonNull,
        >>::Output,
    >,
>
where
    L: Encode + ?Sized + 'a,
    R: Encode + ?Sized + 'a,
    L::Sql<'a>: ColumnSql,
    R::Sql<'a>: ColumnSql,
    <L::Sql<'a> as ColumnSql>::NonNull:
        Arithmetic<<R::Sql<'a> as ColumnSql>::NonNull>,
{
    PhantomData
}

pub fn read_as<R: ReadsColumn<C>, C: ?Sized>(
    _: PhantomData<C>,
) -> PhantomData<R> {
    PhantomData
}

pub fn split_query<S, T, P, Q>(
    _: PhantomData<S>,
    query: Q,
) -> (RawStatement<S, P>, PhantomData<T>)
where
    S: Schema,
    Q: Query<Schema = S, Columns = T, Params = P>,
{
    (query.into_raw(), PhantomData)
}

impl ColumnSql for bool {
    type Class = Numeric;
    type Like<U: ColumnSql + Encode> = U;
    type NonNull = Self;
    type Owned = Self;
}

impl ColumnSql for f64 {
    type Class = Numeric;
    type Like<U: ColumnSql + Encode> = U;
    type NonNull = Self;
    type Owned = Self;
}

impl ColumnSql for i64 {
    type Class = Numeric;
    type Like<U: ColumnSql + Encode> = U;
    type NonNull = Self;
    type Owned = Self;
}

impl ColumnSql for &str {
    type Class = Text;
    type Like<U: ColumnSql + Encode> = U;
    type NonNull = Self;
    type Owned = String;
}

impl ColumnSql for String {
    type Class = Text;
    type Like<U: ColumnSql + Encode> = U;
    type NonNull = Self;
    type Owned = Self;
}

impl ColumnSql for &[u8] {
    type Class = Blob;
    type Like<U: ColumnSql + Encode> = U;
    type NonNull = Self;
    type Owned = Vec<u8>;
}

impl<const N: usize> ColumnSql for &[u8; N] {
    type Class = Blob;
    type Like<U: ColumnSql + Encode> = U;
    type NonNull = Self;
    type Owned = [u8; N];
}

impl<const N: usize> ColumnSql for [u8; N] {
    type Class = Blob;
    type Like<U: ColumnSql + Encode> = U;
    type NonNull = Self;
    type Owned = Self;
}

impl ColumnSql for Vec<u8> {
    type Class = Blob;
    type Like<U: ColumnSql + Encode> = U;
    type NonNull = Self;
    type Owned = Self;
}

impl<T: ColumnSql + Encode> ColumnSql for Option<T> {
    type Class = T::Class;
    type Like<U: ColumnSql + Encode> = Option<U::NonNull>;
    type NonNull = T;
    type Owned = Option<T::Owned>;
}

// The value of an `Any` can be NULL, so anything like it allows NULL too.
impl ColumnSql for Any {
    type Class = Untyped;
    type Like<U: ColumnSql + Encode> = Option<U::NonNull>;
    type NonNull = Self;
    type Owned = Self;
}

impl Encode for Any {
    type Sql<'a> = Self;

    fn encode(&self) -> Self {
        match *self {}
    }
}

impl SqlType for Any {
    fn into_value<'a>(self) -> Value<'a> {
        match self {}
    }
}

impl TryFrom<ValueRef<'_>> for Any {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'_>) -> Result<Self, DecodeError> {
        Err(DecodeError::from_value::<Self>(value))
    }
}

impl Typed for Numeric {}

impl Typed for Text {}

impl Typed for Blob {}

impl<C: Typed> SameClass<C> for C {}

impl<C> SameClass<C> for Untyped {}

impl<C: Typed> SameClass<Untyped> for C {}

// `do_not_recommend` makes errors name the column's type instead of the type
// that owns its values.
#[diagnostic::do_not_recommend]
impl<T: Decode> Readable for T {}

impl<T: ?Sized> CheckType for T {}

impl Arithmetic<Self> for i64 {
    type Output = Self;
}

impl Arithmetic<f64> for i64 {
    type Output = f64;
}

impl Arithmetic<i64> for f64 {
    type Output = Self;
}

impl Arithmetic<Self> for f64 {
    type Output = Self;
}

impl<T: ?Sized> SameAs<T> for T {}

// `do_not_recommend` makes errors name the two types instead of their classes.
#[diagnostic::do_not_recommend]
impl<S: ColumnSql, T: ColumnSql> Fits<T> for S where
    S: FitsAs<S::Class, T::Class, T>
{
}

impl<C: Typed, T> FitsAs<C, C, T> for T {}

impl<C: Typed, T> FitsAs<C, C, Option<T>> for T {}

impl FitsAs<Text, Text, &str> for String {}

impl FitsAs<Text, Text, Option<&str>> for String {}

impl FitsAs<Text, Text, Option<&str>> for Option<String> {}

impl FitsAs<Blob, Blob, &[u8]> for Vec<u8> {}

impl FitsAs<Blob, Blob, Option<&[u8]>> for Vec<u8> {}

impl FitsAs<Blob, Blob, Option<&[u8]>> for Option<Vec<u8>> {}

impl<const N: usize> FitsAs<Blob, Blob, &[u8; N]> for [u8; N] {}

impl<const N: usize> FitsAs<Blob, Blob, Option<&[u8; N]>> for [u8; N] {}

impl<const N: usize> FitsAs<Blob, Blob, Option<&[u8; N]>> for Option<[u8; N]> {}

// A value of any type can be read out of an `Any` or bound to one.
impl<D, S, T> FitsAs<Untyped, D, T> for S {}

impl<C: Typed, S, T> FitsAs<C, Untyped, T> for S {}

// `do_not_recommend` makes errors name the two types instead of their SQL
// types.
#[diagnostic::do_not_recommend]
impl<'a, L, R> Comparable<R> for L
where
    L: Encode + ?Sized + 'a,
    R: Encode + ?Sized + 'a,
    L::Sql<'a>: ColumnSql,
    R::Sql<'a>: ColumnSql,
    <L::Sql<'a> as ColumnSql>::Class:
        SameClass<<R::Sql<'a> as ColumnSql>::Class>,
{
}

// A row with one column is that column's type instead of a tuple with one
// element.
impl<A: Decode> Columns for Cons<A, Nil> {
    type Row = A;
}

/// Spells the list of the given types, followed by the list after the `;`.
macro_rules! cons {
    () => { $crate::typing::Nil };
    (; $tail:ty) => { $tail };
    ($T:ident $(, $rest:ident)* $(; $tail:ty)?) => {
        $crate::typing::Cons<$T, $crate::typing::cons!($($rest),* $(; $tail)?)>
    };
}

pub(crate) use cons;

impl<A> TupleOf<1> for (A,) {
    type List = Cons<A, Nil>;
}

macro_rules! impl_columns_for_list {
    ($length:literal: $($T:ident),+) => {
        impl<$($T: Decode),+> Columns for cons!($($T),+) {
            type Row = ($($T,)+);
        }

        impl<$($T),+> TupleOf<$length> for ($($T,)+) {
            type List = cons!($($T),+);
        }
    };
}

impl_columns_for_list!(2: A, B);
impl_columns_for_list!(3: A, B, C);
impl_columns_for_list!(4: A, B, C, D);
impl_columns_for_list!(5: A, B, C, D, E);
impl_columns_for_list!(6: A, B, C, D, E, F);
impl_columns_for_list!(7: A, B, C, D, E, F, G);
impl_columns_for_list!(8: A, B, C, D, E, F, G, H);
impl_columns_for_list!(9: A, B, C, D, E, F, G, H, I);
impl_columns_for_list!(10: A, B, C, D, E, F, G, H, I, J);
impl_columns_for_list!(11: A, B, C, D, E, F, G, H, I, J, K);
impl_columns_for_list!(12: A, B, C, D, E, F, G, H, I, J, K, L);
impl_columns_for_list!(13: A, B, C, D, E, F, G, H, I, J, K, L, M);
impl_columns_for_list!(14: A, B, C, D, E, F, G, H, I, J, K, L, M, N);
impl_columns_for_list!(15: A, B, C, D, E, F, G, H, I, J, K, L, M, N, O);
impl_columns_for_list!(16: A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P);

impl NoColumns for Nil {}

impl NoColumns for Unchecked {}

impl<L: Columns> ReadInto<L::Row> for L {}

impl<R: FromRow> ReadInto<R> for Unchecked {}

// `do_not_recommend` makes errors name the row and column types instead of
// their SQL types.
#[diagnostic::do_not_recommend]
impl<'a, R, C> ReadsColumn<C> for R
where
    R: Decode,
    C: Encode + ?Sized + 'a,
    C::Sql<'a>: Fits<R::Sql<'a>>,
{
}
