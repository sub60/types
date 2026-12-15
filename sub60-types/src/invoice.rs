use core::ops::Range;
use core::str::FromStr;

use crate::{
    AccountId,
    Addressable,
    Money,
    PaidPlan,
    PaymentMethodKind,
    Resource,
    ResourceId,
    ResourceKind,
    Timestamp,
};

pub type InvoiceId = ResourceId<Invoice>;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Invoice {
    pub id: InvoiceId,
    pub parent_id: AccountId,
    pub created_at: Timestamp,
    pub reason: InvoiceReason,
    pub plan: PaidPlan,
    pub period: Range<Timestamp>,
    pub total: Money,
    pub due_at: Timestamp,
    #[serde(flatten)]
    pub status: InvoiceStatus,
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
pub enum InvoiceReason {
    Start,
    Renewal,
    Upgrade,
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
#[serde(tag = "status", rename_all = "snake_case")]
pub enum InvoiceStatus {
    Open {
        /// Open invoices can have a payment that was started but hasn't settled
        /// yet, e.g. a bank debit that takes a few days.
        pending_payment: Option<Payment>,
    },
    Paid {
        payment: Payment,
        settled_at: Timestamp,
    },
    Void {
        voided_at: Timestamp,
    },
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
pub struct Payment {
    pub method: PaymentMethodKind,
    pub started_at: Timestamp,
}

/// The error returned when parsing text that isn't an [`InvoiceReason`]'s
/// name.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("unknown invoice reason")]
pub struct InvoiceReasonFromStrError;

impl Invoice {
    pub fn is_overdue(&self, now: Timestamp) -> bool {
        match self.status {
            InvoiceStatus::Open { .. } => self.due_at < now,
            InvoiceStatus::Paid { .. } | InvoiceStatus::Void { .. } => false,
        }
    }
}

impl InvoiceReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Renewal => "renewal",
            Self::Upgrade => "upgrade",
        }
    }
}

impl FromStr for InvoiceReason {
    type Err = InvoiceReasonFromStrError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        [Self::Start, Self::Renewal, Self::Upgrade]
            .into_iter()
            .find(|reason| reason.as_str() == name)
            .ok_or(InvoiceReasonFromStrError)
    }
}

impl Resource for Invoice {
    const KIND: ResourceKind = ResourceKind::Invoice;
}

impl Addressable for Invoice {
    fn id(&self) -> InvoiceId {
        self.id
    }
}

impl core::error::Error for InvoiceReasonFromStrError {}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for InvoiceReason {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for InvoiceReason {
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
    fn invoice_reason_round_trips() {
        for reason in [
            InvoiceReason::Start,
            InvoiceReason::Renewal,
            InvoiceReason::Upgrade,
        ] {
            let name = reason.as_str();
            assert_eq!(serde_json::to_value(reason).unwrap(), name);
            assert_eq!(name.parse::<InvoiceReason>(), Ok(reason));
        }

        assert_eq!(
            "cycle".parse::<InvoiceReason>(),
            Err(InvoiceReasonFromStrError)
        );
    }
}
