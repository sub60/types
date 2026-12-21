use core::fmt;
use core::str::FromStr;

use crate::{StoreHash, StoreHashFromStrError};

/// A parsed NARInfo file name of the form `{store_hash}.narinfo`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde_with::DeserializeFromStr))]
pub struct NarInfoFileName {
    /// The store hash in the file name.
    pub store_hash: StoreHash,
}

/// The type of error that can occur when parsing a string into a
/// [`NarInfoFileName`].
#[derive(Debug, PartialEq, Eq, derive_more::Display, cauchy::Error)]
pub enum NarInfoFileNameFromStrError {
    /// THe store hash part is invalid.
    #[display("{_0}")]
    InvalidStoreHash(StoreHashFromStrError),
    /// The string doesn't end with `.narinfo`.
    #[display("missing '.narinfo' extension")]
    MissingNarInfoExtension,
}

impl fmt::Display for NarInfoFileName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.narinfo", self.store_hash)
    }
}

impl FromStr for NarInfoFileName {
    type Err = NarInfoFileNameFromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.strip_suffix(".narinfo")
            .ok_or(NarInfoFileNameFromStrError::MissingNarInfoExtension)?
            .parse()
            .map_err(NarInfoFileNameFromStrError::InvalidStoreHash)
            .map(|store_hash| Self { store_hash })
    }
}

#[cfg(feature = "schemars")]
impl schemars::JsonSchema for NarInfoFileName {
    fn schema_name() -> alloc::borrow::Cow<'static, str> {
        "NarInfoFileName".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A NARInfo file's name, e.g. `….narinfo`.",
            "type": "string",
            "pattern": "^[0-9a-df-np-sv-z]{32}\\.narinfo$",
        })
    }
}
