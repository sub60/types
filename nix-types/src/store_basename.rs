use core::fmt;
use core::str::FromStr;

use crate::{
    StoreHash,
    StoreHashFromStrError,
    StoreName,
    StoreNameFromStrError,
};

/// TODO: docs.
#[derive(Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::SerializeDisplay, serde_with::DeserializeFromStr)
)]
pub struct StoreBasename {
    /// TODO: docs.
    pub hash: StoreHash,

    /// TODO: docs.
    pub name: StoreName,
}

/// The type of error that can occur when parsing a string into a
/// [`StoreBasename`].
#[derive(
    Debug, Copy, Clone, PartialEq, Eq, derive_more::Display, cauchy::Error,
)]
pub enum StoreBaseNameFromStrError {
    /// The hash is invalid.
    Hash(StoreHashFromStrError),

    /// The name is invalid.
    Name(StoreNameFromStrError),

    /// The string is missing a dash (`-`) after the store hash.
    MissingDashAfterHash,
}

/// Parses a string into a [`StoreBasename`] at compile time.
#[macro_export]
macro_rules! store_basename {
    ($basename:expr) => {
        const { $crate::StoreBasename::from_static($basename) }
    };
}

impl StoreBasename {
    #[doc(hidden)]
    pub const fn from_static(s: &'static str) -> Self {
        let Some((hash, dash_and_name)) =
            s.split_at_checked(StoreHash::NUM_CHARACTERS)
        else {
            panic!("the string is shorter than a store hash");
        };

        let Some((dash, name)) = dash_and_name.split_at_checked(1) else {
            panic!("the string has no dash after its store hash");
        };

        let [b'-'] = dash.as_bytes() else {
            panic!("the string has no dash after its store hash");
        };

        Self {
            hash: StoreHash::from_static(hash),
            name: StoreName::from_static(name),
        }
    }
}

impl fmt::Debug for StoreBasename {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{self}\"")
    }
}

impl fmt::Display for StoreBasename {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.hash, self.name)
    }
}

impl FromStr for StoreBasename {
    type Err = StoreBaseNameFromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.len() < StoreHash::NUM_CHARACTERS {
            return Err(StoreBaseNameFromStrError::Hash(
                StoreHashFromStrError::InvalidLength,
            ));
        }

        let (hash_str, dash_and_name) = s.split_at(StoreHash::NUM_CHARACTERS);

        let hash = hash_str.parse().map_err(StoreBaseNameFromStrError::Hash)?;

        if !dash_and_name.starts_with('-') {
            return Err(StoreBaseNameFromStrError::MissingDashAfterHash);
        }

        let name = dash_and_name[1..]
            .parse()
            .map_err(StoreBaseNameFromStrError::Name)?;

        Ok(Self { hash, name })
    }
}

#[cfg(feature = "schemars")]
impl schemars::JsonSchema for StoreBasename {
    fn schema_name() -> alloc::borrow::Cow<'static, str> {
        "StoreBasename".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A store path's basename, e.g. `…-hello-2.12.1`.",
            "type": "string",
            "pattern": "^[0-9a-df-np-sv-z]{32}-[0-9A-Za-z+._?=-]+$",
        })
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for StoreBasename {
    type Sql<'a> = alloc::string::String;

    fn encode(&self) -> alloc::string::String {
        alloc::string::ToString::to_string(self)
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for StoreBasename {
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
        const BASENAME: &str = "0mdqa9w1p6cmli6976v4wi0sw9r4p5pr-hello-2.12.1";
        assert_eq!(
            Ok(crate::store_basename!(BASENAME)),
            BASENAME.parse::<StoreBasename>()
        );
    }
}
