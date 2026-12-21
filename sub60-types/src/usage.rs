use alloc::collections::BTreeMap;

use crate::{CacheId, Resource, ResourceKind, Timestamp};

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct AccountUsage {
    pub caches: CachesUsage,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct CachesUsage {
    pub by_cache: BTreeMap<CacheId, CacheUsage>,
    /// The account's total storage in bytes, with each NAR counted once across
    /// all its caches.
    pub bytes: u64,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct CacheUsage {
    /// The size in bytes of the distinct NARs referenced by the cache.
    pub bytes: u64,
    /// The part of `bytes` that no other cache in the account references.
    pub exclusive_bytes: u64,
    /// The number of store paths in the cache.
    pub path_count: u64,
    /// The time this usage was measured at.
    pub measured_at: Timestamp,
}

impl Resource for AccountUsage {
    const KIND: ResourceKind = ResourceKind::Usage;
}
