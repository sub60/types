use crate::{
    AccountId,
    Addressable,
    CacheName,
    CiJobId,
    Either,
    Resource,
    ResourceId,
    ResourceKind,
    Timestamp,
    UserId,
};

pub type CacheId = ResourceId<Cache>;

/// A public key as written in `trusted-public-keys`.
pub type PublicKey = String;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Cache {
    pub id: CacheId,
    pub parent_id: AccountId,
    pub name: CacheName,
    /// The public half of the key the cache signs its NARInfos with.
    pub public_key: PublicKey,
    /// The public halves of the cache's previous keys, each still signing its
    /// NARInfos until the given timestamp.
    pub retiring_public_keys: Vec<(PublicKey, Timestamp)>,
    /// The public keys verifying the NARInfos signed before they were pushed,
    /// with the time each was added.
    pub client_public_keys: Vec<(PublicKey, Timestamp)>,
    pub priority: u32,
    pub store_dir: String,
    /// Whether the cache is private on a plan that doesn't include private
    /// caches.
    pub suspended: bool,
    pub created_by: Either<UserId, CiJobId>,
    pub created_at: Timestamp,
    /// The cache's usage, or `None` if the caller can't read the billing of the
    /// cache's account.
    pub usage: Option<CacheUsage>,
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
    /// The total byte size of the cache's NARInfos and of the NARs they
    /// reference.
    pub bytes: u64,
    /// The part of `bytes` that no other cache of the account references, i.e.
    /// what deleting the cache would free.
    pub exclusive_bytes: u64,
    /// The number of store paths in the cache.
    pub path_count: u64,
    /// The time this usage was measured at.
    pub measured_at: Timestamp,
}

impl Resource for Cache {
    const KIND: ResourceKind = ResourceKind::Cache;
}

impl Addressable for Cache {
    fn id(&self) -> CacheId {
        self.id
    }
}
