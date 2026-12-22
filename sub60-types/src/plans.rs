use core::str::FromStr;

use crate::Terms;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[schemars(rename = "PlanWith{C}")]
pub struct Plan<C> {
    pub name: PlanName,
    pub terms: Terms<C>,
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
#[serde(rename_all = "snake_case")]
pub enum PlanName {
    Free,
    Insider,
    Pro,
    Business,
    Enterprise,
}

/// The error returned when parsing text that isn't a [`PlanName`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("unknown plan name")]
pub struct PlanNameFromStrError;

impl PlanName {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Insider => "insider",
            Self::Pro => "pro",
            Self::Business => "business",
            Self::Enterprise => "enterprise",
        }
    }
}

impl FromStr for PlanName {
    type Err = PlanNameFromStrError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        [Self::Free, Self::Insider, Self::Pro, Self::Business, Self::Enterprise]
            .into_iter()
            .find(|plan_name| plan_name.as_str() == name)
            .ok_or(PlanNameFromStrError)
    }
}

impl core::error::Error for PlanNameFromStrError {}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for PlanName {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for PlanName {
    type Sql<'r> = &'r str;

    fn decode(text: &str) -> Result<Self, sub60_sql::DecodeError> {
        text.parse().map_err(|error| {
            sub60_sql::DecodeError::new::<Self>(text).with_source(error)
        })
    }
}
