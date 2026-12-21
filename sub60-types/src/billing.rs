use core::ops::Range;

use crate::{
    Addressable,
    BasePlan,
    EmailAddress,
    Money,
    PaidPlan,
    PaymentMethodId,
    Plan,
    Resource,
    ResourceId,
    ResourceKind,
    Timestamp,
};

pub type BillingId = ResourceId<Billing>;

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
    pub id: BillingId,
    /// An email address is only required when subscribing to a paid plan.
    pub email: Option<EmailAddress>,
    pub default_payment_method_id: Option<PaymentMethodId>,
    pub base_plan: BasePlan,
    pub subscription: Option<Subscription>,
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
pub struct Subscription {
    pub plan: PaidPlan,
    pub price: Money,
    /// The price of a GiB-month of cache storage beyond the plan's included
    /// amount, or `None` if the subscription doesn't allow overages.
    pub storage_overage_price: Option<Money>,
    pub current_period: Range<Timestamp>,
    pub max_overage_bytes: u64,
    /// The plan the subscription renews to, or `None` if it ends after the
    /// [current period](Self::current_period).
    pub next_plan: Option<PaidPlan>,
}

impl Billing {
    pub const fn plan(&self) -> Plan {
        match &self.subscription {
            Some(subscription) => Plan::Paid(subscription.plan),
            None => Plan::Base(self.base_plan),
        }
    }
}

impl Resource for Billing {
    const KIND: ResourceKind = ResourceKind::Billing;
}

impl Addressable for Billing {
    fn id(&self) -> BillingId {
        self.id
    }
}
