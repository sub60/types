use crate::{BasePlan, EmailAddress, PaymentMethodId, Resource, ResourceKind};

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Billing {
    pub billing_email: EmailAddress,
    pub default_payment_method_id: Option<PaymentMethodId>,
    pub base_plan: BasePlan,
}

impl Resource for Billing {
    const KIND: ResourceKind = ResourceKind::Billing;
}
