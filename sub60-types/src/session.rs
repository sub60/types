use crate::{
    Addressable,
    IdentityId,
    Resource,
    ResourceId,
    ResourceKind,
    Timestamp,
};

pub type SessionId = ResourceId<Session>;

/// A user's sign-in in a browser.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Session {
    pub id: SessionId,
    pub parent_id: IdentityId,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
    /// A recent time the session authenticated a request, or `None` if it
    /// never has.
    pub recently_used_at: Option<Timestamp>,
}

impl Resource for Session {
    const KIND: ResourceKind = ResourceKind::Session;
}

impl Addressable for Session {
    fn id(&self) -> SessionId {
        self.id
    }
}
