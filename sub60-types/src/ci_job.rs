use core::fmt;
use core::str::FromStr;

use crate::{
    Addressable,
    CommitSha,
    Resource,
    ResourceId,
    ResourceKind,
    Timestamp,
};

pub type CiJobId = ResourceId<CiJob>;

/// A job of a CI run that got a token to act on caches.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct CiJob {
    pub id: CiJobId,

    /// The base URL of the host the job runs on, e.g. `https://github.com`.
    pub host: String,

    /// The software the host runs.
    pub host_software: HostSoftware,

    /// The host's ID for the account owning the job's repository, e.g.
    /// GitHub's `repository_owner_id`.
    pub host_account_id: String,

    /// The host's ID for the job's repository, e.g. GitHub's `repository_id`.
    pub host_repo_id: String,

    /// The name of the job's repository, without its owner's.
    pub host_repo_name: String,

    /// The Git ref the job runs on, e.g. `refs/heads/main`.
    pub git_ref: String,

    /// The commit the job runs on.
    pub commit_sha: CommitSha,

    /// The host's ID for the CI run the job belongs to, e.g. GitHub's
    /// `run_id`.
    pub host_run_id: String,

    /// Which attempt of the run the job belongs to, starting from 1, or `None`
    /// on hosts that don't number the attempts of a run.
    pub run_attempt: Option<u32>,

    /// The URL of the page of the run attempt.
    pub run_url: String,

    /// When the job's token stops being valid.
    pub expires_at: Timestamp,

    pub created_at: Timestamp,
}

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
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum HostSoftware {
    GitHub,
}

/// The error returned when parsing text that isn't a [`HostSoftware`]'s name.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("unknown host software")]
pub struct HostSoftwareFromStrError;

impl HostSoftware {
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GitHub => "github",
        }
    }
}

impl fmt::Display for HostSoftware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for HostSoftware {
    type Err = HostSoftwareFromStrError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            name if name == Self::GitHub.as_str() => Ok(Self::GitHub),
            _ => Err(HostSoftwareFromStrError),
        }
    }
}

impl Resource for CiJob {
    const KIND: ResourceKind = ResourceKind::CiJob;
}

impl Addressable for CiJob {
    fn id(&self) -> CiJobId {
        self.id
    }
}

impl core::error::Error for HostSoftwareFromStrError {}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for HostSoftware {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for HostSoftware {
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

    #[test]
    fn host_software_round_trips() {
        let name = HostSoftware::GitHub.as_str();
        assert_eq!(serde_json::to_value(HostSoftware::GitHub).unwrap(), name);
        assert_eq!(name.parse::<HostSoftware>(), Ok(HostSoftware::GitHub));
        assert_eq!(
            "gitlab".parse::<HostSoftware>(),
            Err(HostSoftwareFromStrError)
        );
    }
}
