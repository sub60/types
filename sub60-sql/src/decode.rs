use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use core::num::NonZero;
use core::{any, error, fmt};

use crate::{SqlType, ValueRef};

pub trait Decode: Sized {
    type Sql<'r>: SqlType + TryFrom<ValueRef<'r>, Error = DecodeError>;

    fn decode(sql: Self::Sql<'_>) -> Result<Self, DecodeError>;
}

/// The error returned when failing to decode a SQL value into a Rust one.
#[derive(Debug)]
pub struct DecodeError {
    type_name: &'static str,
    value: String,
    source: Option<Box<dyn error::Error + Send + Sync>>,
}

impl DecodeError {
    /// Creates an error saying that a `T` couldnt't be decoded from `sql`.
    pub fn new<T>(sql: impl SqlType) -> Self {
        let value = sql.into_value();

        Self {
            type_name: any::type_name::<T>(),
            value: format!("{value:?}"),
            source: None,
        }
    }

    /// Sets the error's [`source`](error::Error::source).
    pub fn with_source(
        mut self,
        source: impl error::Error + Send + Sync + 'static,
    ) -> Self {
        self.source = Some(Box::new(source));
        self
    }

    pub(crate) fn from_value<T>(value: ValueRef<'_>) -> Self {
        Self {
            type_name: any::type_name::<T>(),
            value: format!("{value:?}"),
            source: None,
        }
    }
}

impl Decode for bool {
    type Sql<'r> = Self;

    fn decode(sql: Self) -> Result<Self, DecodeError> {
        Ok(sql)
    }
}

impl Decode for f64 {
    type Sql<'r> = Self;

    fn decode(sql: Self) -> Result<Self, DecodeError> {
        Ok(sql)
    }
}

impl Decode for i64 {
    type Sql<'r> = Self;

    fn decode(sql: Self) -> Result<Self, DecodeError> {
        Ok(sql)
    }
}

impl Decode for u32 {
    type Sql<'r> = i64;

    fn decode(sql: i64) -> Result<Self, DecodeError> {
        Self::try_from(sql)
            .map_err(|err| DecodeError::new::<Self>(sql).with_source(err))
    }
}

macro_rules! impl_decode_for_nonzero {
    ($($int:ty),+) => {$(
        impl Decode for NonZero<$int> {
            type Sql<'r> = i64;

            fn decode(sql: i64) -> Result<Self, DecodeError> {
                <$int>::try_from(sql)
                    .map_err(Into::into)
                    .and_then(Self::try_from)
                    .map_err(|err| DecodeError::new::<Self>(sql).with_source(err))
            }
        }
    )+};
}

impl_decode_for_nonzero!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize
);

impl Decode for String {
    type Sql<'r> = &'r str;

    fn decode(sql: &str) -> Result<Self, DecodeError> {
        Ok(sql.to_owned())
    }
}

impl<const N: usize> Decode for [u8; N] {
    type Sql<'r> = &'r Self;

    fn decode(sql: &Self) -> Result<Self, DecodeError> {
        Ok(*sql)
    }
}

impl Decode for Vec<u8> {
    type Sql<'r> = &'r [u8];

    fn decode(sql: &[u8]) -> Result<Self, DecodeError> {
        Ok(sql.to_vec())
    }
}

impl<T: Decode> Decode for Option<T> {
    type Sql<'r> = Option<T::Sql<'r>>;

    fn decode(sql: Option<T::Sql<'_>>) -> Result<Self, DecodeError> {
        sql.map(T::decode).transpose()
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "couldn't decode {} as {}", self.value, self.type_name)
    }
}

impl error::Error for DecodeError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        self.source.as_deref().map(|source| source as _)
    }
}
