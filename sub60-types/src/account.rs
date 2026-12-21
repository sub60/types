use crate::{
    AccountName,
    Addressable,
    BillingId,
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
    pub billed_to: BillingId,
    pub created_at: Timestamp,
}

impl Resource for Account {
    const KIND: ResourceKind = ResourceKind::Account;
}

impl Addressable for Account {
    fn id(&self) -> AccountId {
        self.id
    }
}
