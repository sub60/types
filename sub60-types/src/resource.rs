use alloc::borrow::Cow;
use core::cmp::Ordering;
use core::fmt;
use core::marker::PhantomData;
use core::str::FromStr;

use crate::{
    Account,
    Anyone,
    Billing,
    Cache,
    CiBinding,
    CiJob,
    Identity,
    Invoice,
    PaymentMethod,
    Robot,
    Session,
    Token,
    User,
};

const BASE62_ALPHABET: &[u8; 62] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

const NUM_DIGITS_AFTER_KIND: usize = 21;

pub trait Resource {
    const KIND: ResourceKind;
}

/// A [`Resource`] that has an ID.
pub trait Addressable: Resource + Sized {
    fn id(&self) -> ResourceId<Self>;
}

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
    serde_with::SerializeDisplay,
    serde_with::DeserializeFromStr,
)]
#[schemars(rename_all = "snake_case")]
// Each kind's u8 repr is the first base62 digit of its IDs' text form, so it
// must never change, be reused after the kind is removed, or be >= 62.
#[repr(u8)]
pub enum ResourceKind {
    Access = 5,
    Account = 1,
    Anyone = 3,
    Billing = 13,
    Cache = 2,
    CiBinding = 7,
    CiJob = 12,
    Identity = 10,
    Invoice = 8,
    PaymentMethod = 11,
    Robot = 6,
    Session = 9,
    StorePath = 14,
    Token = 4,
    Usage = 15,
    User = 0,
}

#[derive(
    cauchy::Copy,
    cauchy::Clone,
    cauchy::Eq,
    cauchy::Hash,
    serde_with::SerializeDisplay,
    serde_with::DeserializeFromStr,
)]
pub struct ResourceId<R: Addressable>([u8; 15], PhantomData<fn() -> R>);

#[derive(
    Copy,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    schemars::JsonSchema,
    serde_with::SerializeDisplay,
    serde_with::DeserializeFromStr,
)]
#[schemars(with = "String", extend("pattern" = "^[0-9A-Za-z]{22}$"))]
pub struct AnyResourceId {
    kind: ResourceKind,
    random: [u8; 15],
}

/// The error returned when parsing text that isn't a [`ResourceKind`]'s name.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("unknown resource")]
pub struct ResourceKindFromStrError;

/// The error returned when converting bytes that aren't an ID of the expected
/// kind.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("the bytes are an ID of another kind")]
pub struct ResourceIdFromBytesError;

/// The error returned when parsing text that isn't an ID of the expected kind.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("invalid ID")]
pub struct ResourceIdFromStrError;

/// The error returned when converting an [`AnyResourceId`] whose kind isn't the
/// expected one.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("the ID is of another kind")]
pub struct ResourceIdKindMismatchError;

impl ResourceKind {
    /// Every kind of resource.
    pub const ALL: [Self; 16] = [
        Self::Access,
        Self::Account,
        Self::Anyone,
        Self::Billing,
        Self::Cache,
        Self::CiBinding,
        Self::CiJob,
        Self::Identity,
        Self::Invoice,
        Self::PaymentMethod,
        Self::Robot,
        Self::Session,
        Self::StorePath,
        Self::Token,
        Self::Usage,
        Self::User,
    ];

    /// Every kind of resource that has IDs.
    const WITH_IDS: [Self; 13] = [
        kind_of::<Account>(),
        kind_of::<Anyone>(),
        kind_of::<Billing>(),
        kind_of::<Cache>(),
        kind_of::<CiBinding>(),
        kind_of::<CiJob>(),
        kind_of::<Identity>(),
        kind_of::<Invoice>(),
        kind_of::<PaymentMethod>(),
        kind_of::<Robot>(),
        kind_of::<Session>(),
        kind_of::<Token>(),
        kind_of::<User>(),
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Access => "access",
            Self::Account => "account",
            Self::Anyone => "anyone",
            Self::Billing => "billing",
            Self::Cache => "cache",
            Self::CiBinding => "ci_binding",
            Self::CiJob => "ci_job",
            Self::Identity => "identity",
            Self::Invoice => "invoice",
            Self::PaymentMethod => "payment_method",
            Self::Robot => "robot",
            Self::Session => "session",
            Self::StorePath => "store_path",
            Self::Token => "token",
            Self::Usage => "usage",
            Self::User => "user",
        }
    }

    /// Returns whether resources of this kind have IDs.
    pub const fn has_ids(self) -> bool {
        let mut idx = 0;
        while idx < Self::WITH_IDS.len() {
            if Self::WITH_IDS[idx] as u8 == self as u8 {
                return true;
            }
            idx += 1;
        }
        false
    }

    /// Returns whether a resource of kind `self` can be an ancestor of one of
    /// kind `other`.
    ///
    /// Note that this follows CLRS's convention of counting a node as its own
    /// ancestor, so `kind.is_ancestor_of(kind)` is always `true`.
    pub const fn is_ancestor_of(self, other: Self) -> bool {
        if self as u8 == other as u8 {
            return true;
        }

        let parents = other.parents();
        let mut idx = 0;

        while idx < parents.len() {
            if self.is_ancestor_of(parents[idx]) {
                return true;
            }
            idx += 1;
        }

        false
    }

    /// Returns the kinds that a resource of this kind can have as its parent.
    pub const fn parents(self) -> &'static [Self] {
        match self {
            Self::Account
            | Self::Anyone
            | Self::Billing
            | Self::CiJob
            | Self::User => &[],
            Self::Cache | Self::Robot | Self::Usage => &[Self::Account],
            Self::CiBinding | Self::StorePath => &[Self::Cache],
            Self::Identity => &[Self::User],
            Self::Invoice | Self::PaymentMethod => &[Self::Billing],
            Self::Session => &[Self::Identity],
            Self::Token => &[Self::User, Self::Robot],
            Self::Access => &Self::WITH_IDS,
        }
    }

    const fn from_repr(repr: u8) -> Option<Self> {
        let mut idx = 0;
        while idx < Self::ALL.len() {
            if Self::ALL[idx] as u8 == repr {
                return Some(Self::ALL[idx]);
            }
            idx += 1;
        }
        None
    }
}

impl<R: Addressable> ResourceId<R> {
    #[inline]
    pub const fn from_bytes(
        bytes: [u8; 16],
    ) -> Result<Self, ResourceIdFromBytesError> {
        match bytes {
            [kind, random @ ..] if kind == R::KIND as u8 => {
                Ok(Self::new(random))
            },
            _ => Err(ResourceIdFromBytesError),
        }
    }

    #[inline]
    pub fn from_rng(rng: &mut impl rand_core::CryptoRng) -> Self {
        let mut random = [0; 15];
        rng.fill_bytes(&mut random);
        Self::new(random)
    }

    /// Creates a new [`ResourceId`] from the given random bytes.
    #[inline]
    pub const fn new(random: [u8; 15]) -> Self {
        // Makes sure at compile time that `R` is in `WITH_IDS`.
        const {
            assert!(R::KIND.has_ids(), "resources of that kind don't have IDs");
        }
        Self(random, PhantomData)
    }

    #[inline]
    pub const fn to_bytes(self) -> [u8; 16] {
        let mut bytes = [R::KIND as u8; 16];
        bytes.split_at_mut(1).1.copy_from_slice(&self.0);
        bytes
    }
}

impl AnyResourceId {
    #[inline]
    pub const fn from_bytes(
        bytes: [u8; 16],
    ) -> Result<Self, ResourceIdFromBytesError> {
        let [kind_repr, random @ ..] = bytes;
        match ResourceKind::from_repr(kind_repr) {
            Some(kind) if kind.has_ids() => Ok(Self { kind, random }),
            _ => Err(ResourceIdFromBytesError),
        }
    }

    #[inline]
    pub const fn kind(self) -> ResourceKind {
        self.kind
    }

    #[inline]
    pub const fn to_bytes(self) -> [u8; 16] {
        let mut bytes = [self.kind as u8; 16];
        bytes.split_at_mut(1).1.copy_from_slice(&self.random);
        bytes
    }
}

impl<R: Addressable> fmt::Debug for ResourceId<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}Id({self})", R::KIND)
    }
}

impl fmt::Debug for AnyResourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}Id({self})", self.kind)
    }
}

impl fmt::Display for ResourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<R: Addressable> fmt::Display for ResourceId<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_id(R::KIND, &self.0, f)
    }
}

impl fmt::Display for AnyResourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_id(self.kind, &self.random, f)
    }
}

impl<R: Addressable, S: Addressable> PartialEq<ResourceId<S>>
    for ResourceId<R>
{
    fn eq(&self, other: &ResourceId<S>) -> bool {
        AnyResourceId::from(*self) == AnyResourceId::from(*other)
    }
}

impl<R: Addressable, S: Addressable> PartialOrd<ResourceId<S>>
    for ResourceId<R>
{
    fn partial_cmp(&self, other: &ResourceId<S>) -> Option<Ordering> {
        AnyResourceId::from(*self).partial_cmp(&AnyResourceId::from(*other))
    }
}

impl<R: Addressable> Ord for ResourceId<R> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.cmp(&other.0)
    }
}

impl FromStr for ResourceKind {
    type Err = ResourceKindFromStrError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|resource| resource.as_str() == name)
            .ok_or(ResourceKindFromStrError)
    }
}

impl<R: Addressable> FromStr for ResourceId<R> {
    type Err = ResourceIdFromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match parse_id(s)? {
            (kind, random) if kind == R::KIND => Ok(Self::new(random)),
            _ => Err(ResourceIdFromStrError),
        }
    }
}

impl FromStr for AnyResourceId {
    type Err = ResourceIdFromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match parse_id(s)? {
            (kind, random) if kind.has_ids() => Ok(Self { kind, random }),
            _ => Err(ResourceIdFromStrError),
        }
    }
}

impl<R: Addressable> From<ResourceId<R>> for AnyResourceId {
    #[inline]
    fn from(id: ResourceId<R>) -> Self {
        Self { kind: R::KIND, random: id.0 }
    }
}

impl<R: Addressable> TryFrom<AnyResourceId> for ResourceId<R> {
    type Error = ResourceIdKindMismatchError;

    #[inline]
    fn try_from(id: AnyResourceId) -> Result<Self, Self::Error> {
        if id.kind == R::KIND {
            Ok(Self::new(id.random))
        } else {
            Err(ResourceIdKindMismatchError)
        }
    }
}

impl<R: Addressable> schemars::JsonSchema for ResourceId<R> {
    fn schema_name() -> Cow<'static, str> {
        format!("{:?}Id", R::KIND).into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let kind = char::from(BASE62_ALPHABET[R::KIND as usize]);
        schemars::json_schema!({
            "type": "string",
            "pattern": format!("^{kind}[0-9A-Za-z]{{21}}$"),
        })
    }
}

impl core::error::Error for ResourceKindFromStrError {}

impl core::error::Error for ResourceIdFromBytesError {}

impl core::error::Error for ResourceIdFromStrError {}

impl core::error::Error for ResourceIdKindMismatchError {}

const fn kind_of<R: Addressable>() -> ResourceKind {
    R::KIND
}

fn write_id(
    kind: ResourceKind,
    random: &[u8; 15],
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    let mut padded = [0; 16];
    padded[1..].copy_from_slice(random);
    let mut number = u128::from_be_bytes(padded);

    let mut digits = [0; 1 + NUM_DIGITS_AFTER_KIND];
    digits[0] = BASE62_ALPHABET[kind as usize];

    for digit in digits[1..].iter_mut().rev() {
        *digit = BASE62_ALPHABET[(number % 62) as usize];
        number /= 62;
    }

    f.write_str(str::from_utf8(&digits).expect("digits are ASCII"))
}

fn parse_id(
    s: &str,
) -> Result<(ResourceKind, [u8; 15]), ResourceIdFromStrError> {
    let mut bytes = s.bytes();

    let kind = bytes
        .next()
        .and_then(|digit| BASE62_ALPHABET.iter().position(|&c| c == digit))
        .and_then(|repr| ResourceKind::from_repr(repr as u8))
        .ok_or(ResourceIdFromStrError)?;

    if bytes.len() != NUM_DIGITS_AFTER_KIND {
        return Err(ResourceIdFromStrError);
    }

    let mut number = 0u128;

    for digit in bytes {
        let value = BASE62_ALPHABET
            .iter()
            .position(|&c| c == digit)
            .ok_or(ResourceIdFromStrError)?;

        number = number * 62 + value as u128;
    }

    // The digits can encode numbers that don't fit in 15 bytes.
    if number >> 120 != 0 {
        return Err(ResourceIdFromStrError);
    }

    let [_, random @ ..] = number.to_be_bytes();
    Ok((kind, random))
}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for ResourceKind {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for ResourceKind {
    type Sql<'r> = &'r str;

    fn decode(text: &str) -> Result<Self, sub60_sql::DecodeError> {
        text.parse().map_err(|error| {
            sub60_sql::DecodeError::new::<Self>(text).with_source(error)
        })
    }
}

#[cfg(feature = "sql")]
impl<R: Addressable> sub60_sql::Encode for ResourceId<R> {
    type Sql<'a>
        = [u8; 16]
    where
        Self: 'a;

    fn encode(&self) -> [u8; 16] {
        self.to_bytes()
    }
}

#[cfg(feature = "sql")]
impl<R: Addressable> sub60_sql::Decode for ResourceId<R> {
    type Sql<'r> = &'r [u8; 16];

    fn decode(bytes: &[u8; 16]) -> Result<Self, sub60_sql::DecodeError> {
        Self::from_bytes(*bytes)
            .map_err(|_| sub60_sql::DecodeError::new::<Self>(bytes))
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for AnyResourceId {
    type Sql<'a> = [u8; 16];

    fn encode(&self) -> [u8; 16] {
        self.to_bytes()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for AnyResourceId {
    type Sql<'r> = &'r [u8; 16];

    fn decode(bytes: &[u8; 16]) -> Result<Self, sub60_sql::DecodeError> {
        Self::from_bytes(*bytes)
            .map_err(|_| sub60_sql::DecodeError::new::<Self>(bytes))
    }
}

#[cfg(test)]
mod tests {
    use alloc::format;
    use alloc::string::ToString;

    use super::*;
    use crate::{AccountId, BillingId, UserId};

    #[test]
    fn resource_names_round_trip() {
        for resource in ResourceKind::ALL {
            let name = resource.as_str();
            assert_eq!(name.parse(), Ok(resource));
            assert_eq!(serde_json::to_value(resource).unwrap(), name);
            assert_eq!(
                serde_json::from_value::<ResourceKind>(name.into()).unwrap(),
                resource
            );
        }
    }

    #[test]
    fn display_from_str_roundtrip() {
        for random in [[0; 15], [0xff; 15], *b"0123456789abcde"] {
            let id = AccountId::new(random);
            let text = id.to_string();
            assert_eq!(text.len(), 1 + NUM_DIGITS_AFTER_KIND, "{text}");
            assert!(text.starts_with('1'), "{text}");
            assert_eq!(text.parse::<AccountId>(), Ok(id), "{text}");
        }
    }

    #[test]
    fn bytes_roundtrip() {
        let id = AccountId::new(*b"0123456789abcde");
        let bytes = id.to_bytes();
        assert_eq!(bytes[0], 1);
        assert_eq!(AccountId::from_bytes(bytes), Ok(id));
        assert_eq!(UserId::from_bytes(bytes), Err(ResourceIdFromBytesError));
    }

    #[test]
    fn ids_sort_by_kind_then_random_bytes() {
        let user = UserId::new([0xff; 15]);
        let first = AccountId::new([0; 15]);
        let last = AccountId::new([0xff; 15]);

        assert!(user < first);
        assert_ne!(user, last);
        assert_eq!(first.cmp(&last), Ordering::Less);

        let mut ids: [AnyResourceId; 3] =
            [last.into(), user.into(), first.into()];
        ids.sort();
        assert_eq!(ids, [user.into(), first.into(), last.into()]);
    }

    #[test]
    fn display_pads_with_zeros() {
        assert_eq!(
            AccountId::new([0; 15]).to_string(),
            "1000000000000000000000"
        );
    }

    #[test]
    fn from_str_rejects_invalid_text() {
        let text = UserId::new([7; 15]).to_string();
        let digits = &text[1..];

        for text in [
            // Another kind's.
            AccountId::new([7; 15]).to_string(),
            // Wrong length.
            text[1..].to_owned(),
            format!("{text}0"),
            // Not base62.
            format!("0{}-", &digits[1..]),
            // More than 15 bytes after the kind.
            format!("0{}", "z".repeat(NUM_DIGITS_AFTER_KIND)),
        ] {
            assert_eq!(
                text.parse::<UserId>(),
                Err(ResourceIdFromStrError),
                "{text}"
            );
        }
    }

    #[test]
    fn serde_roundtrip() {
        let id = AccountId::new(*b"0123456789abcde");
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, format!("\"{id}\""));
        assert_eq!(serde_json::from_str::<AccountId>(&json).unwrap(), id);
    }

    #[test]
    fn any_resource_id_roundtrip() {
        let id = BillingId::new(*b"0123456789abcde");
        let any = AnyResourceId::from(id);
        assert!(any.to_string().starts_with('D'));
        assert_eq!(any.to_string(), id.to_string());
        assert_eq!(id.to_string().parse::<AnyResourceId>(), Ok(any));
        assert_eq!(AnyResourceId::from_bytes(id.to_bytes()), Ok(any));
        assert_eq!(BillingId::from_bytes(any.to_bytes()), Ok(id));
        assert_eq!(
            UserId::from_bytes(any.to_bytes()),
            Err(ResourceIdFromBytesError)
        );
    }

    #[test]
    fn any_resource_id_of_a_kind_without_ids_is_refused() {
        let mut bytes = AccountId::new(*b"0123456789abcde").to_bytes();
        bytes[0] = ResourceKind::Access as u8;
        assert_eq!(
            AnyResourceId::from_bytes(bytes),
            Err(ResourceIdFromBytesError)
        );

        let mut text = AccountId::new(*b"0123456789abcde").to_string();
        text.replace_range(..1, "5");
        assert_eq!(text.parse::<AnyResourceId>(), Err(ResourceIdFromStrError));
    }
}
