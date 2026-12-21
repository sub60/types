use core::fmt;
use core::str::FromStr;

use smol_str::SmolStr;

/// The type representing the name of a derivation in the Nix store.
///
/// This is the part of a store path that comes after the hash and a dash, e.g
/// `"hello"` in `"/nix/store/0123456789abcdfghijklmnpqrsvwxyz-hello"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde_with::DeserializeFromStr))]
pub struct StoreName(SmolStr);

/// Parses a string into a [`StoreName`] at compile time.
#[macro_export]
macro_rules! store_name {
    ($name:expr) => {
        const { $crate::StoreName::from_static($name) }
    };
}

impl StoreName {
    const MAX_LEN: usize = 211;

    /// Returns the name as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    #[doc(hidden)]
    pub const fn from_static(s: &'static str) -> Self {
        if Self::validate(s).is_err() {
            panic!("the string isn't a valid store name");
        }
        Self(SmolStr::new_static(s))
    }

    const fn is_byte_valid(byte: u8) -> bool {
        matches!(byte, b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'+' | b'-' | b'.' | b'_' | b'?' | b'=')
    }

    const fn validate(s: &str) -> Result<(), StoreNameFromStrError> {
        if s.is_empty() {
            return Err(StoreNameFromStrError::Empty);
        }

        if s.len() > Self::MAX_LEN {
            return Err(StoreNameFromStrError::TooLong);
        }

        let bytes = s.as_bytes();

        let mut offset = 0;
        while offset < bytes.len() {
            if !Self::is_byte_valid(bytes[offset]) {
                return Err(StoreNameFromStrError::InvalidCharacter {
                    character: crate::char_at(s, offset),
                    offset,
                });
            }
            offset += 1;
        }

        match bytes {
            [b'.'] => Err(StoreNameFromStrError::StringIsDot),
            [b'.', b'-', ..] => {
                Err(StoreNameFromStrError::FirstDashSeparatedComponentIsDot)
            },
            [b'.', b'.'] => Err(StoreNameFromStrError::StringIsDoubleDot),
            [b'.', b'.', b'-', ..] => Err(
                StoreNameFromStrError::FirstDashSeparatedComponentIsDoubleDot,
            ),
            _ => Ok(()),
        }
    }
}

/// The type of error that can occur when parsing a string into a [`StoreName`].
#[derive(
    Debug, Copy, Clone, PartialEq, Eq, derive_more::Display, cauchy::Error,
)]
pub enum StoreNameFromStrError {
    /// The string was empty.
    #[display("Nix store name can't be empty")]
    Empty,

    /// The string was longer than 211 characters.
    #[display(
        "Nix store name can't be longer than {} characters",
        StoreName::MAX_LEN
    )]
    TooLong,

    /// The name contains an invalid character at the given offset.
    #[display(
        "Nix store name contains an invalid character at offset {offset}: \
         '{character}'"
    )]
    InvalidCharacter {
        /// The invalid character.
        character: char,

        /// The offset of the first instance of the invalid character in the
        /// string.
        offset: usize,
    },

    /// The string was a `.`, which is not a valid name.
    #[display("Nix store name can't be a dot ('.')")]
    StringIsDot,

    /// The string was a `..`, which is not a valid name.
    #[display("Nix store name can't be a double dot ('..')")]
    StringIsDoubleDot,

    /// The part of the string before the first dash is a `.`, which is not
    /// allowed.
    #[display(
        "The part of the name before the first dash can't be a dot ('.')"
    )]
    FirstDashSeparatedComponentIsDot,

    /// The part of the string before the first dash is a `..`, which is not
    /// allowed.
    #[display(
        "The part of the name before the first dash can't be a double dot \
         ('..')"
    )]
    FirstDashSeparatedComponentIsDoubleDot,
}

impl fmt::Display for StoreName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(f)
    }
}

impl FromStr for StoreName {
    type Err = StoreNameFromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::validate(s)?;
        Ok(Self(SmolStr::new(s)))
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for StoreName {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for StoreName {
    type Sql<'r> = &'r str;

    fn decode(text: &str) -> Result<Self, sub60_sql::DecodeError> {
        text.parse().map_err(|error| {
            sub60_sql::DecodeError::new::<Self>(text).with_source(error)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_matches_from_str() {
        const NAME: &str = "hello-2.12.1";
        assert_eq!(Ok(crate::store_name!(NAME)), NAME.parse::<StoreName>());
    }
}
