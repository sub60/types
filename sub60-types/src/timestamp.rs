use core::ops::Add;
use core::time::Duration;

/// A point in time with second-level precision.
#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    schemars::JsonSchema,
)]
#[schemars(description = "A point in time, as the number of seconds since \
                          the UNIX epoch.")]
pub struct Timestamp(u64);

impl Timestamp {
    /// Returns the number of seconds between the UNIX epoch and the
    /// timestamp.
    #[inline]
    pub const fn as_secs(self) -> u64 {
        self.0
    }

    /// Creates the timestamp `secs` seconds after the UNIX epoch.
    #[inline]
    pub const fn from_secs(secs: u64) -> Self {
        Self(secs)
    }

    /// Returns the time from `earlier` to the timestamp, or zero if `earlier`
    /// is later.
    #[inline]
    pub const fn saturating_duration_since(self, earlier: Self) -> Duration {
        Duration::from_secs(self.0.saturating_sub(earlier.0))
    }
}

/// The timestamp `duration` after the UNIX epoch, rounded down to the second.
impl From<Duration> for Timestamp {
    #[inline]
    fn from(duration: Duration) -> Self {
        Self(duration.as_secs())
    }
}

/// The time between the UNIX epoch and the timestamp.
impl From<Timestamp> for Duration {
    #[inline]
    fn from(timestamp: Timestamp) -> Self {
        Self::from_secs(timestamp.0)
    }
}

impl Add<Duration> for Timestamp {
    type Output = Self;

    #[inline]
    fn add(self, duration: Duration) -> Self {
        Self(self.0 + duration.as_secs())
    }
}

impl serde::Serialize for Timestamp {
    #[inline]
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(self.0)
    }
}

impl<'de> serde::Deserialize<'de> for Timestamp {
    #[inline]
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        u64::deserialize(deserializer).map(Self)
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for Timestamp {
    type Sql<'a> = i64;

    fn encode(&self) -> i64 {
        // No real timestamp is 2^63 seconds after the epoch.
        i64::try_from(self.0).unwrap_or(i64::MAX)
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for Timestamp {
    type Sql<'r> = i64;

    fn decode(secs: i64) -> Result<Self, sub60_sql::DecodeError> {
        u64::try_from(secs).map(Self).map_err(|error| {
            sub60_sql::DecodeError::new::<Self>(secs).with_source(error)
        })
    }
}
