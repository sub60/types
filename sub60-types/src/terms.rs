use core::time::Duration;

use crate::Money;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[schemars(rename = "TermsWith{C}")]
pub struct Terms<C> {
    pub caches: CachesTerms,
    pub charges: C,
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
pub struct CachesTerms {
    /// The number of bytes of storage included in the plan.
    pub included_bytes: u64,
    /// The price of a GiB-month of storage beyond the included amount, or
    /// `None` if the plan has no overage.
    pub overage_price: Option<Money>,
    /// Whether the account can have private caches.
    pub allows_private: bool,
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
pub struct NoCharges;

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Charges {
    pub price: Money,
    pub payment: PaymentTerms,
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
pub struct PaymentTerms {
    /// The time between when an invoice is issued and when it's due, in
    /// seconds.
    #[serde(with = "secs")]
    #[schemars(with = "u64")]
    pub due_after: Duration,
}

/// Serializes a [`Duration`] as its number of whole seconds.
mod secs {
    use core::time::Duration;

    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(
        duration: &Duration,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(duration.as_secs())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Duration, D::Error> {
        u64::deserialize(deserializer).map(Duration::from_secs)
    }
}
