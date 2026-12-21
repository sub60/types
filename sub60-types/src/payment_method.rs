use crate::{Addressable, BillingId, Resource, ResourceId, ResourceKind};

pub type PaymentMethodId = ResourceId<PaymentMethod>;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct PaymentMethod {
    pub id: PaymentMethodId,
    pub parent_id: BillingId,
    #[serde(flatten)]
    pub kind: PaymentMethodKind,
}

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PaymentMethodKind {
    Card {
        /// The card's network, e.g. `visa` or `mastercard`.
        brand: String,
        /// The last four digits of the card's number.
        last4: String,
        expiration_month: u8,
        expiration_year: u16,
    },
}

impl Resource for PaymentMethod {
    const KIND: ResourceKind = ResourceKind::PaymentMethod;
}

impl Addressable for PaymentMethod {
    fn id(&self) -> PaymentMethodId {
        self.id
    }
}
