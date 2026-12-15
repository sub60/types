use crate::{
    Addressable,
    CacheId,
    Operation,
    Principal,
    Resource,
    ResourceId,
    ResourceKind,
    Timestamp,
};

pub type CiBindingId = ResourceId<CiBinding>;

/// A way for CI jobs to get access to a cache.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct CiBinding {
    pub id: CiBindingId,
    pub parent_id: CacheId,
    pub jobs: CiJobs,
    pub permissions: Vec<Operation>,
    pub created_by: Principal,
    pub created_at: Timestamp,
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
#[serde(tag = "host", rename_all = "snake_case")]
pub enum CiJobs {
    GithubActions {
        owner_id: u64,
        /// `None` matches all of the owner's repos.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        repository_id: Option<u64>,
        /// The Git ref (e.g. `refs/heads/main`) or `None` to match any ref.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        r#ref: Option<String>,
    },
}

impl Resource for CiBinding {
    const KIND: ResourceKind = ResourceKind::CiBinding;
}

impl Addressable for CiBinding {
    fn id(&self) -> CiBindingId {
        self.id
    }
}
