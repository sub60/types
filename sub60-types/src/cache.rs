use nix_types::CachePublicKey;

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
    pub public_key: CachePublicKey,
    /// The public halves of the cache's previous keys, each still signing its
    /// NARInfos until the given timestamp.
    pub retiring_public_keys: Vec<(CachePublicKey, Timestamp)>,
    /// The public keys verifying the NARInfos signed before they were pushed,
    /// with the time each was added.
    pub client_public_keys: Vec<(CachePublicKey, Timestamp)>,
    pub priority: u32,
    pub store_dir: String,
    /// Whether the cache is private on a plan that doesn't include private
    /// caches.
    pub suspended: bool,
    pub created_by: Either<UserId, CiJobId>,
    pub created_at: Timestamp,
}

impl Resource for Cache {
    const KIND: ResourceKind = ResourceKind::Cache;
}

impl Addressable for Cache {
    fn id(&self) -> CacheId {
        self.id
    }
}
