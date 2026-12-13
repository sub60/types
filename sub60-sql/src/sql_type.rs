use crate::Value;

/// A trait for the Rust types that map directly to SQL values.
///
/// This trait can't be implemented outside of this crate because `ValueRef` and
/// `Value` are not exported. Downstream consumers that want to bind their own
/// types to queries or read them from rows should instead implement
/// [`Encode`](crate::Encode) and [`Decode`](crate::Decode) on them, with one of
/// the implementors of this trait as their `Sql` GAT.
pub trait SqlType: Sized {
    #[doc(hidden)]
    fn into_value<'a>(self) -> Value<'a>
    where
        Self: 'a;
}

impl SqlType for bool {
    fn into_value<'a>(self) -> Value<'a> {
        self.into()
    }
}

impl SqlType for f64 {
    fn into_value<'a>(self) -> Value<'a> {
        self.into()
    }
}

impl SqlType for i64 {
    fn into_value<'a>(self) -> Value<'a> {
        self.into()
    }
}

impl SqlType for &str {
    fn into_value<'a>(self) -> Value<'a>
    where
        Self: 'a,
    {
        self.into()
    }
}

impl SqlType for String {
    fn into_value<'a>(self) -> Value<'a> {
        self.into()
    }
}

impl SqlType for &[u8] {
    fn into_value<'a>(self) -> Value<'a>
    where
        Self: 'a,
    {
        self.into()
    }
}

impl<const N: usize> SqlType for &[u8; N] {
    fn into_value<'a>(self) -> Value<'a>
    where
        Self: 'a,
    {
        self.into()
    }
}

impl<const N: usize> SqlType for [u8; N] {
    fn into_value<'a>(self) -> Value<'a> {
        self.into()
    }
}

impl SqlType for Vec<u8> {
    fn into_value<'a>(self) -> Value<'a> {
        self.into()
    }
}

impl<T: SqlType> SqlType for Option<T> {
    fn into_value<'a>(self) -> Value<'a>
    where
        Self: 'a,
    {
        self.map_or(Value::Null, T::into_value)
    }
}
