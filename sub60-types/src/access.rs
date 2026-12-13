use crate::{
    Action,
    AnyResourceId,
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
    pub blocked: Vec<BlockedPattern>,
    pub created_by: Principal,
    pub created_at: Timestamp,
}

#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(try_from = "BlockedPatternRepr", into = "BlockedPatternRepr")]
pub struct BlockedPattern {
    action: Option<Action>,
    resource: Option<ResourceKind>,
}

#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "BlockedPattern")]
struct BlockedPatternRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    action: Option<Action>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resource: Option<ResourceKind>,
}

/// The error returned when trying to construct a [`BlockedPattern`] that names
/// [`Access`].
//
// TODO: explain why we don't allow blocking access.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("access can't be blocked")]
pub struct BlockedAccessError;

impl BlockedPattern {
    /// Returns the action, or `None` for any.
    pub const fn action(self) -> Option<Action> {
        self.action
    }

    /// Returns whether the pattern blocks `action` on resources of the given
    /// kind.
    pub fn blocks(self, action: Action, resource: ResourceKind) -> bool {
        // Access is never blocked.
        resource != ResourceKind::Access
            && self.action.is_none_or(|blocked| blocked == action)
            && self.resource.is_none_or(|blocked| blocked == resource)
    }

    /// Returns the resource, or `None` for any (except [`Access`]).
    pub const fn resource(self) -> Option<ResourceKind> {
        self.resource
    }

    pub fn try_new(
        action: Option<Action>,
        resource: Option<ResourceKind>,
    ) -> Result<Self, BlockedAccessError> {
        if resource == Some(ResourceKind::Access) {
            Err(BlockedAccessError)
        } else {
            Ok(Self { action, resource })
        }
    }
}

impl core::error::Error for BlockedAccessError {}

impl From<BlockedPattern> for BlockedPatternRepr {
    fn from(pattern: BlockedPattern) -> Self {
        let BlockedPattern { action, resource } = pattern;
        Self { action, resource }
    }
}

impl TryFrom<BlockedPatternRepr> for BlockedPattern {
    type Error = BlockedAccessError;

    fn try_from(repr: BlockedPatternRepr) -> Result<Self, Self::Error> {
        Self::try_new(repr.action, repr.resource)
    }
}

impl Resource for Access {
    const KIND: ResourceKind = ResourceKind::Access;
}
