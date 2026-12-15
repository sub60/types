use crate::{
    AccountName,
    Addressable,
    Resource,
    ResourceId,
    ResourceKind,
    Timestamp,
};

pub type AccountId = ResourceId<Account>;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Account {
    pub id: AccountId,
    pub name: AccountName,
    pub kind: AccountKind,
    /// The time the account was created.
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
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Personal,
    Org,
}

/// TODO: docs.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct AccountSummary {
    pub id: AccountId,
    pub name: AccountName,
    pub kind: AccountKind,
}

impl Resource for Account {
    const KIND: ResourceKind = ResourceKind::Account;
}

impl Addressable for Account {
    fn id(&self) -> AccountId {
        self.id
    }
}
