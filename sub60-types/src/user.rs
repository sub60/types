use crate::{AccountSummary, Addressable, Resource, ResourceId, ResourceKind};

pub type UserId = ResourceId<User>;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct User {
    pub id: UserId,
    /// The user's personal account, or `None` if it hasn't been created yet.
    pub account: Option<AccountSummary>,
}

impl Resource for User {
    const KIND: ResourceKind = ResourceKind::User;
}

impl Addressable for User {
    fn id(&self) -> UserId {
        self.id
    }
}
