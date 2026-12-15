use core::fmt;
use core::str::FromStr;

use crate::{
    AccountId,
    Addressable,
    AnyResourceId,
    Expiration,
    PermissionPattern,
    Principal,
    Resource,
    ResourceId,
    ResourceIdFromStrError,
    ResourceIdKindMismatchError,
    ResourceKind,
    RobotId,
    Timestamp,
};

pub type TokenId = ResourceId<Token>;

/// A token acting as its account or robot.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Token {
    pub id: TokenId,
    pub parent_id: TokenOwner,
    pub description: String,
    pub permissions: Vec<PermissionPattern>,
    pub created_by: Principal,
    pub created_at: Timestamp,
    pub expires_at: Expiration,
    /// A recent time the token authenticated a request, or `None` if it never
    /// has.
    pub recently_used_at: Option<Timestamp>,
}

/// The personal account or robot a token acts as.
#[derive(
    Copy,
    Clone,
    PartialEq,
    Eq,
    Hash,
    schemars::JsonSchema,
    serde_with::SerializeDisplay,
    serde_with::DeserializeFromStr,
)]
#[schemars(untagged)]
pub enum TokenOwner {
    Account(AccountId),
    Robot(RobotId),
}

impl Resource for Token {
    const KIND: ResourceKind = ResourceKind::Token;
}

impl Addressable for Token {
    fn id(&self) -> TokenId {
        self.id
    }
}

impl fmt::Debug for TokenOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Account(id) => id.fmt(f),
            Self::Robot(id) => id.fmt(f),
        }
    }
}

impl fmt::Display for TokenOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Account(id) => id.fmt(f),
            Self::Robot(id) => id.fmt(f),
        }
    }
}

impl FromStr for TokenOwner {
    type Err = ResourceIdFromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<AnyResourceId>()?
            .try_into()
            .map_err(|_| ResourceIdFromStrError)
    }
}

impl From<TokenOwner> for AnyResourceId {
    fn from(owner: TokenOwner) -> Self {
        match owner {
            TokenOwner::Account(id) => id.into(),
            TokenOwner::Robot(id) => id.into(),
        }
    }
}

impl TryFrom<AnyResourceId> for TokenOwner {
    type Error = ResourceIdKindMismatchError;

    fn try_from(id: AnyResourceId) -> Result<Self, Self::Error> {
        match id.kind() {
            ResourceKind::Account => id.try_into().map(Self::Account),
            ResourceKind::Robot => id.try_into().map(Self::Robot),
            _ => Err(ResourceIdKindMismatchError),
        }
    }
}
