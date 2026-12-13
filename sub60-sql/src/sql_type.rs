use crate::{DecodeError, Value, ValueRef};

/// A trait for the Rust types that map directly to SQL values.
///
/// This trait can't be implemented outside of this crate because `ValueRef` and
/// `Value` are not exported. Downstream consumers that want to bind their own
/// types to queries or read them from rows should instead implement
/// [`Encode`](crate::Encode) and [`Decode`](crate::Decode) on them, with one of
/// the implementors of this trait as their `Sql` GAT.
pub trait SqlType<'a>:
    Into<Value<'a>> + TryFrom<ValueRef<'a>, Error = DecodeError>
{
}

impl SqlType<'_> for bool {}

impl SqlType<'_> for f64 {}

impl SqlType<'_> for i64 {}

impl<'a> SqlType<'a> for &'a str {}

impl SqlType<'_> for String {}

impl<'a> SqlType<'a> for &'a [u8] {}

impl<'a, const N: usize> SqlType<'a> for &'a [u8; N] {}

impl<const N: usize> SqlType<'_> for [u8; N] {}

impl SqlType<'_> for Vec<u8> {}

impl<'a, T: SqlType<'a>> SqlType<'a> for Option<T> {}
