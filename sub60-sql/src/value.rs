use alloc::borrow::Cow;
use core::fmt;

use crate::{Decode, DecodeError};

#[derive(Debug, PartialEq)]
pub enum Value<'a> {
    Blob(Cow<'a, [u8]>),
    Integer(i64),
    Null,
    Real(f64),
    Text(Cow<'a, str>),
}

#[derive(PartialEq)]
pub enum ValueRef<'a> {
    Blob(&'a [u8]),
    Integer(i64),
    Null,
    /// A number whose type – either integer or real – was lost on the way from
    /// the database.
    Number(f64),
    Real(f64),
    /// Text that hasn't been checked to be valid UTF-8 yet.
    Text(&'a [u8]),
}

impl<'a> ValueRef<'a> {
    pub(crate) fn decode<T: Decode>(self) -> Result<T, DecodeError> {
        <T::Sql<'a>>::try_from(self).and_then(T::decode)
    }
}

impl fmt::Debug for ValueRef<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blob(bytes) => f.debug_tuple("Blob").field(bytes).finish(),
            Self::Integer(integer) => {
                f.debug_tuple("Integer").field(integer).finish()
            },
            Self::Null => f.write_str("Null"),
            Self::Number(number) => {
                f.debug_tuple("Number").field(number).finish()
            },
            Self::Real(real) => f.debug_tuple("Real").field(real).finish(),
            Self::Text(bytes) => f
                .debug_tuple("Text")
                .field(&String::from_utf8_lossy(bytes))
                .finish(),
        }
    }
}

impl From<bool> for Value<'_> {
    fn from(boolean: bool) -> Self {
        Self::Integer(i64::from(boolean))
    }
}

impl From<f64> for Value<'_> {
    fn from(real: f64) -> Self {
        Self::Real(real)
    }
}

impl From<i64> for Value<'_> {
    fn from(integer: i64) -> Self {
        Self::Integer(integer)
    }
}

impl<'a, 'b: 'a> From<&'b str> for Value<'a> {
    fn from(text: &'b str) -> Self {
        Self::Text(Cow::Borrowed(text))
    }
}

impl From<String> for Value<'_> {
    fn from(text: String) -> Self {
        Self::Text(Cow::Owned(text))
    }
}

impl<'a, 'b: 'a> From<&'b [u8]> for Value<'a> {
    fn from(bytes: &'b [u8]) -> Self {
        Self::Blob(Cow::Borrowed(bytes))
    }
}

impl<'a, 'b: 'a, const N: usize> From<&'b [u8; N]> for Value<'a> {
    fn from(bytes: &'b [u8; N]) -> Self {
        Self::Blob(Cow::Borrowed(bytes))
    }
}

impl<const N: usize> From<[u8; N]> for Value<'_> {
    fn from(bytes: [u8; N]) -> Self {
        Self::Blob(Cow::Owned(bytes.to_vec()))
    }
}

impl From<Vec<u8>> for Value<'_> {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Blob(Cow::Owned(bytes))
    }
}

impl<'a, T: Into<Self>> From<Option<T>> for Value<'a> {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

impl TryFrom<ValueRef<'_>> for bool {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'_>) -> Result<Self, DecodeError> {
        match value {
            ValueRef::Integer(0) | ValueRef::Number(0.0) => Ok(false),
            ValueRef::Integer(1) | ValueRef::Number(1.0) => Ok(true),
            value => Err(DecodeError::from_value::<Self>(value)),
        }
    }
}

impl TryFrom<ValueRef<'_>> for f64 {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'_>) -> Result<Self, DecodeError> {
        match value {
            ValueRef::Number(real) | ValueRef::Real(real) => Ok(real),
            value => Err(DecodeError::from_value::<Self>(value)),
        }
    }
}

impl TryFrom<ValueRef<'_>> for i64 {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'_>) -> Result<Self, DecodeError> {
        match value {
            ValueRef::Integer(integer) => Ok(integer),
            // The upper bound is exclusive because `i64::MAX` (2^63 -1) rounds
            // up to 2^63 as an f64.
            ValueRef::Number(number)
                if number.fract() == 0.0
                    && number >= Self::MIN as f64
                    && number < Self::MAX as f64 =>
            {
                #[expect(clippy::cast_possible_truncation)]
                Ok(number as Self)
            },
            value => Err(DecodeError::from_value::<Self>(value)),
        }
    }
}

impl<'a> TryFrom<ValueRef<'a>> for &'a str {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'a>) -> Result<Self, DecodeError> {
        match value {
            ValueRef::Text(bytes) => str::from_utf8(bytes).map_err(|error| {
                DecodeError::from_value::<Self>(value).with_source(error)
            }),
            value => Err(DecodeError::from_value::<Self>(value)),
        }
    }
}

impl TryFrom<ValueRef<'_>> for String {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'_>) -> Result<Self, DecodeError> {
        <&str>::try_from(value).map(ToOwned::to_owned)
    }
}

impl<'a> TryFrom<ValueRef<'a>> for &'a [u8] {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'a>) -> Result<Self, DecodeError> {
        match value {
            ValueRef::Blob(bytes) => Ok(bytes),
            value => Err(DecodeError::from_value::<Self>(value)),
        }
    }
}

impl<'a, const N: usize> TryFrom<ValueRef<'a>> for &'a [u8; N] {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'a>) -> Result<Self, DecodeError> {
        match value {
            ValueRef::Blob(bytes) => bytes.try_into().map_err(|_| {
                DecodeError::from_value::<Self>(ValueRef::Blob(bytes))
            }),
            value => Err(DecodeError::from_value::<Self>(value)),
        }
    }
}

impl<const N: usize> TryFrom<ValueRef<'_>> for [u8; N] {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'_>) -> Result<Self, DecodeError> {
        <&[u8; N]>::try_from(value).copied()
    }
}

impl TryFrom<ValueRef<'_>> for Vec<u8> {
    type Error = DecodeError;

    fn try_from(value: ValueRef<'_>) -> Result<Self, DecodeError> {
        <&[u8]>::try_from(value).map(ToOwned::to_owned)
    }
}

impl<'a, T: TryFrom<ValueRef<'a>, Error = DecodeError>> TryFrom<ValueRef<'a>>
    for Option<T>
{
    type Error = DecodeError;

    fn try_from(value: ValueRef<'a>) -> Result<Self, DecodeError> {
        match value {
            ValueRef::Null => Ok(None),
            value => T::try_from(value).map(Some),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_number_decodes_as_integer() {
        assert_eq!(i64::try_from(ValueRef::Number(3.0)).unwrap(), 3);
    }

    #[test]
    fn fractional_number_does_not_decode_as_integer() {
        assert!(i64::try_from(ValueRef::Number(3.5)).is_err());
    }

    #[test]
    fn out_of_range_number_does_not_decode_as_integer() {
        assert!(i64::try_from(ValueRef::Number(2f64.powi(63))).is_err());
    }

    #[test]
    fn number_decodes_as_real() {
        assert_eq!(f64::try_from(ValueRef::Number(3.0)).unwrap(), 3.0);
    }

    #[test]
    fn integer_does_not_decode_as_real() {
        assert!(f64::try_from(ValueRef::Integer(3)).is_err());
    }

    #[test]
    fn blob_decodes_as_array_of_its_length() {
        assert_eq!(
            <[u8; 2]>::try_from(ValueRef::Blob(&[1, 2])).unwrap(),
            [1, 2]
        );
    }

    #[test]
    fn blob_does_not_decode_as_array_of_another_length() {
        assert!(<&[u8; 16]>::try_from(ValueRef::Blob(&[0; 15])).is_err());
        assert!(<[u8; 16]>::try_from(ValueRef::Blob(&[0; 17])).is_err());
    }
}
