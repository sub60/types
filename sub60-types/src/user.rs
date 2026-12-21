use crate::{Addressable, Resource, ResourceId, ResourceKind};

pub type UserId = ResourceId<User>;

#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct User {
    pub id: UserId,
}

impl Resource for User {
    const KIND: ResourceKind = ResourceKind::User;
}

impl Addressable for User {
    fn id(&self) -> UserId {
        self.id
    }
}
