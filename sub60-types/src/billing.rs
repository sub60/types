use core::ops::Range;

use crate::{
    Addressable,
    BasePlan,
    EmailAddress,
    PaidPlan,
    PaymentMethodId,
    Plan,
    Resource,
    ResourceId,
    ResourceKind,
    Terms,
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
    pub base_terms: Terms,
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
    pub terms: Terms,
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

    /// The [current plan](Self::plan)'s terms.
    pub const fn terms(&self) -> &Terms {
        match &self.subscription {
            Some(subscription) => &subscription.terms,
            None => &self.base_terms,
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
