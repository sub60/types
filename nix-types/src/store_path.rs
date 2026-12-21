use core::fmt::{self, Display};
use core::str::FromStr;

use crate::{
    NixStoreLiteral,
    StoreBaseNameFromStrError,
    StoreBasename,
    StoreHash,
};

/// The type representing a Nix store path.
///
/// It consists of a store directory (usually `"/nix/store"`), a 32-character
/// hash, and a name.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::SerializeDisplay, serde_with::DeserializeFromStr)
)]
pub struct StorePath<StoreDir = NixStoreLiteral> {
    store_dir: StoreDir,
    basename: StoreBasename,
}

/// The type of error that can occur when parsing a string into a [`StorePath`].
#[derive(
    Debug, Copy, Clone, PartialEq, Eq, derive_more::Display, cauchy::Error,
)]
pub enum StorePathFromStrError<StoreDir> {
    /// The path's store directory is invalid.
    StoreDir(StoreDir),

    /// The path's basename is invalid.
    BaseName(StoreBaseNameFromStrError),

    /// The string is missing a forward slash (`/`) after the store directory.
    MissingSlashAfterStoreDir,
}

impl StorePath {
    /// Creates a new [`StorePath`] with the given hash and name.
    pub fn new(basename: StoreBasename) -> Self {
        Self { store_dir: NixStoreLiteral, basename }
    }
}

impl<StoreDir> StorePath<StoreDir> {
    /// Returns the basename of this [`StorePath`].
    pub fn basename(&self) -> &StoreBasename {
        &self.basename
    }

    /// Returns the hash component of this [`StorePath`].
    pub fn hash(&self) -> &StoreHash {
        &self.basename.hash
    }

    /// Returns the hash component of this [`StorePath`], consuming `self`.
    pub fn into_hash(self) -> StoreHash {
        self.basename.hash
    }

    /// Returns the store directory component of this [`StorePath`].
    pub fn store_dir(&self) -> &StoreDir {
        &self.store_dir
    }

    /// Converts this [`StorePath`] to a new one with the given store
    /// directory.
    ///
    /// This together with [`StorePath::new`] allows to create a [`StorePath`]
    /// with different store directory than `"/nix/store"`.
    pub fn with_store_dir<NewDir>(self, new_dir: NewDir) -> StorePath<NewDir> {
        StorePath { store_dir: new_dir, basename: self.basename }
    }

    pub(crate) fn fmt_display(
        store_dir: &StoreDir,
        basename: &StoreBasename,
        f: &mut fmt::Formatter,
    ) -> fmt::Result
    where
        StoreDir: fmt::Display,
    {
        write!(f, "{}/{}", store_dir, basename)
    }
}

impl<StoreDir: Display> fmt::Debug for StorePath<StoreDir> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{self}\"")
    }
}

impl<StoreDir: Display> fmt::Display for StorePath<StoreDir> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Self::fmt_display(&self.store_dir, &self.basename, f)
    }
}

impl<StoreDir: FromStr> FromStr for StorePath<StoreDir> {
    type Err = StorePathFromStrError<StoreDir::Err>;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some(store_dir_len) = memchr::memrchr(b'/', s.as_bytes()) else {
            return Err(StorePathFromStrError::MissingSlashAfterStoreDir);
        };

        let (store_dir_str, slash_and_basename) = s.split_at(store_dir_len);

        let store_dir =
            store_dir_str.parse().map_err(StorePathFromStrError::StoreDir)?;

        let basename = slash_and_basename[1..]
            .parse()
            .map_err(StorePathFromStrError::BaseName)?;

        Ok(Self { store_dir, basename })
    }
}

#[cfg(feature = "schemars")]
impl<StoreDir> schemars::JsonSchema for StorePath<StoreDir> {
    fn schema_name() -> alloc::borrow::Cow<'static, str> {
        "StorePath".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "A Nix store path, e.g. `/nix/store/…-hello-2.12.1`.",
            "type": "string",
            "pattern": "^.*/[0-9a-df-np-sv-z]{32}-[0-9A-Za-z+._?=-]+$",
        })
    }
}
