use crate::{
    AnyResourceId,
    OperationPattern,
    PermissionPattern,
    Principal,
    Resource,
    ResourceKind,
    Timestamp,
};

/// A principal's access to a resource.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Access {
    pub parent_id: AnyResourceId,
    pub principal: Principal,
    pub permissions: Vec<PermissionPattern>,
    pub blocked: Vec<OperationPattern>,
    pub created_by: Principal,
    pub created_at: Timestamp,
}

impl Resource for Access {
    const KIND: ResourceKind = ResourceKind::Access;
}
