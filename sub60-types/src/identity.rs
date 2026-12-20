use crate::{
    Addressable,
    Resource,
    ResourceId,
    ResourceKind,
    Timestamp,
    UserId,
};

pub type IdentityId = ResourceId<Identity>;

/// A way a user can sign in to their account.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Identity {
    pub id: IdentityId,
    pub parent_id: UserId,
    /// Who vouches for the person, e.g. `https://github.com`.
    pub issuer: String,
    /// The issuer's permanent ID for the person.
    pub subject: String,
    /// A human-readable name for the identity, e.g. a GitHub handle.
    pub display_name: String,
    pub created_at: Timestamp,
}

impl Resource for Identity {
    const KIND: ResourceKind = ResourceKind::Identity;
}

impl Addressable for Identity {
    fn id(&self) -> IdentityId {
        self.id
    }
}
