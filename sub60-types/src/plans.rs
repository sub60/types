use core::str::FromStr;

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
#[serde(untagged)]
pub enum Plan {
    Base(BasePlan),
    Paid(PaidPlan),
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
pub enum BasePlan {
    Free,
    Insider,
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
pub enum PaidPlan {
    Pro,
    Business,
    Enterprise,
}

/// The error returned when parsing text that isn't a [`BasePlan`]'s name.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("unknown base plan")]
pub struct BasePlanFromStrError;

/// The error returned when parsing text that isn't a [`PaidPlan`]'s name.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("unknown paid plan")]
pub struct PaidPlanFromStrError;

impl BasePlan {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Insider => "insider",
        }
    }
}

impl PaidPlan {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pro => "pro",
            Self::Business => "business",
            Self::Enterprise => "enterprise",
        }
    }
}

impl FromStr for BasePlan {
    type Err = BasePlanFromStrError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        [Self::Free, Self::Insider]
            .into_iter()
            .find(|plan| plan.as_str() == name)
            .ok_or(BasePlanFromStrError)
    }
}

impl FromStr for PaidPlan {
    type Err = PaidPlanFromStrError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        [Self::Pro, Self::Business, Self::Enterprise]
            .into_iter()
            .find(|plan| plan.as_str() == name)
            .ok_or(PaidPlanFromStrError)
    }
}

impl core::error::Error for BasePlanFromStrError {}

impl core::error::Error for PaidPlanFromStrError {}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for BasePlan {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for BasePlan {
    type Sql<'r> = &'r str;

    fn decode(text: &str) -> Result<Self, sub60_sql::DecodeError> {
        text.parse().map_err(|error| {
            sub60_sql::DecodeError::new::<Self>(text).with_source(error)
        })
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for PaidPlan {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for PaidPlan {
    type Sql<'r> = &'r str;

    fn decode(text: &str) -> Result<Self, sub60_sql::DecodeError> {
        text.parse().map_err(|error| {
            sub60_sql::DecodeError::new::<Self>(text).with_source(error)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_name_round_trips<T>(value: T, name: &str)
    where
        T: FromStr<Err: core::fmt::Debug>
            + serde::Serialize
            + PartialEq
            + core::fmt::Debug,
    {
        assert_eq!(serde_json::to_value(&value).unwrap(), name);
        assert_eq!(name.parse::<T>().unwrap(), value);
    }

    #[test]
    fn plans_round_trip() {
        for plan in [BasePlan::Free, BasePlan::Insider] {
            assert_name_round_trips(plan, plan.as_str());
        }

        for plan in [PaidPlan::Pro, PaidPlan::Business, PaidPlan::Enterprise] {
            assert_name_round_trips(plan, plan.as_str());
        }
    }

    #[test]
    fn unknown_names_dont_parse() {
        assert_eq!("Pro".parse::<PaidPlan>(), Err(PaidPlanFromStrError));
        assert_eq!("free".parse::<PaidPlan>(), Err(PaidPlanFromStrError));
        assert_eq!("pro".parse::<BasePlan>(), Err(BasePlanFromStrError));
    }
}
