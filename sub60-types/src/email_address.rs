use alloc::string::String;
use core::fmt;
use core::ops::Deref;
use core::str::FromStr;

/// An email address validated against [RFC 5321]'s `Mailbox`, with a
/// [`Dot-string`] local part and a [`Domain`] containing at least one dot.
///
/// [RFC 5321]: https://www.rfc-editor.org/rfc/rfc5321#section-4.1.2
/// [`Dot-string`]: https://en.wikipedia.org/wiki/Email_address#Local-part
/// [`Domain`]: https://en.wikipedia.org/wiki/Email_address#Domain
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Hash,
    schemars::JsonSchema,
    serde_with::SerializeDisplay,
    serde_with::DeserializeFromStr,
)]
#[schemars(
    description = "",
    extend(
        "format" = "email",
        "maxLength" = Self::MAX_LEN,
        "pattern" = r"^(?=[^@]{1,64}@)[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+(?:\.[A-Za-z0-9!#$%&'*+/=?^_`{|}~-]+)*@[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?)+$",
    )
)]
pub struct EmailAddress(String);

/// The type of error that can occur when parsing a string into an
/// [`EmailAddress`].
#[derive(Debug, PartialEq, Eq, derive_more::Display, cauchy::Error)]
pub enum EmailAddressFromStrError {
    /// The string was longer than the [maximum](EmailAddress::MAX_LEN) length.
    #[display(
        "Email address cannot be longer than {} characters",
        EmailAddress::MAX_LEN
    )]
    TooLong,

    /// The string has no `@`.
    #[display("Email address must contain an '@'")]
    MissingAt,

    /// The part before the `@` isn't a valid `Dot-string`, or is longer than
    /// [`MAX_LOCAL_PART_LEN`](EmailAddress::MAX_LOCAL_PART_LEN).
    #[display("Email address has an invalid part before the '@'")]
    InvalidLocalPart,

    /// The part after the `@` isn't a valid domain.
    #[display("Email address has an invalid domain")]
    InvalidDomain,
}

impl EmailAddress {
    /// The maximum length of an email address, in bytes.
    pub const MAX_LEN: usize = 254;

    /// The maximum length of the part before the `@`, in bytes.
    pub const MAX_LOCAL_PART_LEN: usize = 64;

    fn validate(s: &str) -> Result<(), EmailAddressFromStrError> {
        if s.len() > Self::MAX_LEN {
            return Err(EmailAddressFromStrError::TooLong);
        }

        let (local, domain) =
            s.split_once('@').ok_or(EmailAddressFromStrError::MissingAt)?;

        let is_atom = |atom: &str| {
            !atom.is_empty()
                && atom.bytes().all(|byte| {
                    byte.is_ascii_alphanumeric()
                        || b"!#$%&'*+/=?^_`{|}~-".contains(&byte)
                })
        };

        if local.len() > Self::MAX_LOCAL_PART_LEN
            || !local.split('.').all(is_atom)
        {
            return Err(EmailAddressFromStrError::InvalidLocalPart);
        }

        let is_label = |label: &str| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        };

        if !domain.contains('.') || !domain.split('.').all(is_label) {
            return Err(EmailAddressFromStrError::InvalidDomain);
        }

        Ok(())
    }
}

impl fmt::Display for EmailAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for EmailAddress {
    type Err = EmailAddressFromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::validate(s)?;
        Ok(Self(s.into()))
    }
}

impl TryFrom<&str> for EmailAddress {
    type Error = <Self as FromStr>::Err;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl Deref for EmailAddress {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for EmailAddress {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for EmailAddress {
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
    fn accepts_valid_addresses() {
        for s in [
            "a@b.c",
            "john@example.com",
            "first.last+tag@mail.example.co.uk",
            "x!#$%&'*+/=?^_`{|}~-@a-b.c",
        ] {
            assert!(s.parse::<EmailAddress>().is_ok(), "{s}");
        }
    }

    #[test]
    fn rejects_invalid_addresses() {
        let cases = [
            ("john.example.com", EmailAddressFromStrError::MissingAt),
            ("@example.com", EmailAddressFromStrError::InvalidLocalPart),
            ("jo hn@example.com", EmailAddressFromStrError::InvalidLocalPart),
            (".john@example.com", EmailAddressFromStrError::InvalidLocalPart),
            ("john.@example.com", EmailAddressFromStrError::InvalidLocalPart),
            ("jo..hn@example.com", EmailAddressFromStrError::InvalidLocalPart),
            ("john@", EmailAddressFromStrError::InvalidDomain),
            ("a@b", EmailAddressFromStrError::InvalidDomain),
            ("john@example..com", EmailAddressFromStrError::InvalidDomain),
            ("john@-example.com", EmailAddressFromStrError::InvalidDomain),
            ("john@example.com.", EmailAddressFromStrError::InvalidDomain),
            ("a@b@c", EmailAddressFromStrError::InvalidDomain),
        ];
        for (s, error) in cases {
            assert_eq!(s.parse::<EmailAddress>().unwrap_err(), error, "{s}");
        }
    }

    #[test]
    fn rejects_long_addresses_and_labels() {
        let label = "a".repeat(63);
        let longest = format!("aa@{label}.{label}.{label}.{}", "a".repeat(59));
        assert_eq!(longest.len(), EmailAddress::MAX_LEN);
        assert!(longest.parse::<EmailAddress>().is_ok());
        assert_eq!(
            format!("a{longest}").parse::<EmailAddress>().unwrap_err(),
            EmailAddressFromStrError::TooLong,
        );
        assert_eq!(
            format!("a@{}.com", "a".repeat(64))
                .parse::<EmailAddress>()
                .unwrap_err(),
            EmailAddressFromStrError::InvalidDomain,
        );
        let local = "a".repeat(EmailAddress::MAX_LOCAL_PART_LEN);
        assert!(format!("{local}@example.com").parse::<EmailAddress>().is_ok());
        assert_eq!(
            format!("a{local}@example.com")
                .parse::<EmailAddress>()
                .unwrap_err(),
            EmailAddressFromStrError::InvalidLocalPart,
        );
    }
}
