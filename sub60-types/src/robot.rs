use crate::{
    AccountId,
    Addressable,
    Resource,
    ResourceId,
    ResourceKind,
    Timestamp,
    UserId,
};

pub type RobotId = ResourceId<Robot>;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Robot {
    pub id: RobotId,
    pub parent_id: AccountId,
    pub description: String,
    pub created_by: UserId,
    pub created_at: Timestamp,
}

impl Resource for Robot {
    const KIND: ResourceKind = ResourceKind::Robot;
}

impl Addressable for Robot {
    fn id(&self) -> RobotId {
        self.id
    }
}
