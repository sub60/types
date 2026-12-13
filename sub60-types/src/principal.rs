use core::fmt;
use core::str::FromStr;

use crate::{
    AccountId,
    AnyResourceId,
    AnyoneId,
    CiJobId,
    ResourceIdFromStrError,
    ResourceIdKindMismatchError,
    ResourceKind,
    RobotId,
    SessionId,
    TokenId,
    UserId,
};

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
pub enum Principal {
    User(UserId),
    Account(AccountId),
    Robot(RobotId),
    Anyone(AnyoneId),
    Session(SessionId),
    Token(TokenId),
    CiJob(CiJobId),
}

impl fmt::Debug for Principal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User(id) => id.fmt(f),
            Self::Account(id) => id.fmt(f),
            Self::Robot(id) => id.fmt(f),
            Self::Anyone(id) => id.fmt(f),
            Self::Session(id) => id.fmt(f),
            Self::Token(id) => id.fmt(f),
            Self::CiJob(id) => id.fmt(f),
        }
    }
}

impl fmt::Display for Principal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User(id) => id.fmt(f),
            Self::Account(id) => id.fmt(f),
            Self::Robot(id) => id.fmt(f),
            Self::Anyone(id) => id.fmt(f),
            Self::Session(id) => id.fmt(f),
            Self::Token(id) => id.fmt(f),
            Self::CiJob(id) => id.fmt(f),
        }
    }
}

impl FromStr for Principal {
    type Err = ResourceIdFromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<AnyResourceId>()?
            .try_into()
            .map_err(|_| ResourceIdFromStrError)
    }
}

impl From<Principal> for AnyResourceId {
    fn from(principal: Principal) -> Self {
        match principal {
            Principal::User(id) => id.into(),
            Principal::Account(id) => id.into(),
            Principal::Robot(id) => id.into(),
            Principal::Anyone(id) => id.into(),
            Principal::Session(id) => id.into(),
            Principal::Token(id) => id.into(),
            Principal::CiJob(id) => id.into(),
        }
    }
}

impl TryFrom<AnyResourceId> for Principal {
    type Error = ResourceIdKindMismatchError;

    fn try_from(id: AnyResourceId) -> Result<Self, Self::Error> {
        match id.kind() {
            ResourceKind::User => id.try_into().map(Self::User),
            ResourceKind::Account => id.try_into().map(Self::Account),
            ResourceKind::Robot => id.try_into().map(Self::Robot),
            ResourceKind::Anyone => id.try_into().map(Self::Anyone),
            ResourceKind::Session => id.try_into().map(Self::Session),
            ResourceKind::Token => id.try_into().map(Self::Token),
            ResourceKind::CiJob => id.try_into().map(Self::CiJob),
            _ => Err(ResourceIdKindMismatchError),
        }
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for Principal {
    type Sql<'a> = [u8; 16];

    fn encode(&self) -> [u8; 16] {
        AnyResourceId::from(*self).to_bytes()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for Principal {
    type Sql<'r> = &'r [u8; 16];

    fn decode(bytes: &[u8; 16]) -> Result<Self, sub60_sql::DecodeError> {
        AnyResourceId::from_bytes(*bytes)
            .ok()
            .and_then(|id| Self::try_from(id).ok())
            .ok_or_else(|| sub60_sql::DecodeError::new::<Self>(bytes))
    }
}
