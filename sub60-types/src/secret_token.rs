//! Secret tokens that clients authenticate their requests with.

use core::str::FromStr;
use core::{error, fmt};

use rand_core::CryptoRng;
use sha2::{Digest, Sha256};

/// A secret token that clients authenticate their requests with.
///
/// Its text form is `sub60_`, then its kind as one base62 digit, then its other
/// bytes in base62. Base62 only uses alphanumeric characters, so
/// double-clicking a token selects all of it.
pub struct SecretToken(
    /// The token's [`SecretTokenKind`], then 20 random bytes, then a 4 byte
    /// big-endian CRC32 checksum of both.
    ///
    /// 20 random bytes are the 160 bits RFC 6749 recommends. The checksum lets
    /// tools like secret scanners tell tokens from random text offline.
    [u8; 25],
);

/// What a [`SecretToken`] authenticates.
//
// Each kind's u8 repr is part of the token's bytes, so it must never change, be
// reused after the kind is removed, or be >= 62.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum SecretTokenKind {
    Token = 0,
    CiJob = 1,
    Session = 2,
}

/// The SHA-256 hash of a [`SecretToken`].
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
pub struct SecretTokenHash([u8; 32]);

/// The error returned when parsing text that isn't a [`SecretToken`]'s.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct ParseSecretTokenError;

impl SecretToken {
    const PREFIX: &str = "sub60_";

    const ALPHABET: &[u8; 62] =
        b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

    /// The number of base62 digits needed for any 24 bytes, the ones after the
    /// kind, since `62^33 > 2^192`. Shorter encodings are padded with leading
    /// zeros.
    const NUM_DIGITS_AFTER_KIND: usize = 33;

    /// The number of base62 digits in the text form, including the kind's.
    const NUM_DIGITS: usize = 1 + Self::NUM_DIGITS_AFTER_KIND;

    /// Returns the token's bytes.
    #[inline]
    pub fn as_bytes(&self) -> &[u8; 25] {
        &self.0
    }

    /// Returns the token's text form, which is what clients send.
    ///
    /// `SecretToken` doesn't implement [`Display`](fmt::Display) to prevent its
    /// secret text from being accidentally printed (e.g. in log files). This
    /// method is the explicit way to get that text, and the [`FromStr`] impl
    /// parses the text the returned value displays.
    #[inline]
    pub fn as_display(&self) -> impl fmt::Display {
        fmt::from_fn(|f| {
            let [kind, mut bytes @ ..] = self.0;

            let mut digits = [0; Self::NUM_DIGITS];
            digits[0] = Self::ALPHABET[usize::from(kind)];

            // Repeatedly divides the bytes after the kind, as a big-endian
            // number, by 62, and takes the remainders as the digits, from the
            // least significant.
            for digit in digits[1..].iter_mut().rev() {
                let mut remainder = 0u16;
                for byte in &mut bytes {
                    let acc = (remainder << 8) | u16::from(*byte);
                    *byte = (acc / 62) as u8;
                    remainder = acc % 62;
                }
                *digit = Self::ALPHABET[usize::from(remainder)];
            }

            f.write_str(Self::PREFIX)?;
            f.write_str(str::from_utf8(&digits).expect("digits are ASCII"))
        })
    }

    /// Creates a token from its bytes.
    ///
    /// Returns `None` if the bytes aren't a token's.
    #[inline]
    pub fn from_bytes(bytes: [u8; 25]) -> Option<Self> {
        SecretTokenKind::from_byte(bytes[0])?;
        (bytes[21..] == Self::checksum(&bytes)).then_some(Self(bytes))
    }

    /// Creates a new random token of the given kind.
    #[inline]
    pub fn generate(kind: SecretTokenKind, rng: &mut impl CryptoRng) -> Self {
        let mut random = [0; 20];
        rng.fill_bytes(&mut random);
        Self::new(kind, random)
    }

    /// Returns the token's hash.
    #[inline]
    pub fn hash(&self) -> SecretTokenHash {
        SecretTokenHash(Sha256::digest(self.0).into())
    }

    /// Returns what the token authenticates.
    #[inline]
    pub fn kind(&self) -> SecretTokenKind {
        SecretTokenKind::from_byte(self.0[0]).expect("checked on creation")
    }

    /// Creates a token of the given kind from its random bytes.
    #[inline]
    pub fn new(kind: SecretTokenKind, random: [u8; 20]) -> Self {
        let mut bytes = [0; 25];
        bytes[0] = kind as u8;
        bytes[1..21].copy_from_slice(&random);
        let checksum = Self::checksum(&bytes);
        bytes[21..].copy_from_slice(&checksum);
        Self(bytes)
    }

    /// Returns the checksum of the kind and random bytes of the given token
    /// bytes.
    fn checksum(bytes: &[u8; 25]) -> [u8; 4] {
        crc32fast::hash(&bytes[..21]).to_be_bytes()
    }
}

impl SecretTokenKind {
    #[inline]
    fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Token),
            1 => Some(Self::CiJob),
            2 => Some(Self::Session),
            _ => None,
        }
    }
}

impl SecretTokenHash {
    /// Returns the hash's bytes.
    #[inline]
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    #[inline]
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl fmt::Debug for SecretToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretToken(..)")
    }
}

impl fmt::Debug for SecretTokenHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretTokenHash(")?;
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))?;
        f.write_str(")")
    }
}

impl fmt::Display for ParseSecretTokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid token")
    }
}

impl FromStr for SecretToken {
    type Err = ParseSecretTokenError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let digits = text
            .strip_prefix(Self::PREFIX)
            .ok_or(ParseSecretTokenError)?
            .as_bytes();

        let [kind_digit, digits @ ..] = digits else {
            return Err(ParseSecretTokenError);
        };

        if digits.len() != Self::NUM_DIGITS_AFTER_KIND {
            return Err(ParseSecretTokenError);
        }

        let digit_value = |digit: &u8| {
            Self::ALPHABET
                .iter()
                .position(|c| c == digit)
                .ok_or(ParseSecretTokenError)
        };

        let mut bytes = [0u8; 25];

        bytes[0] = digit_value(kind_digit)? as u8;

        for digit in digits {
            let value = digit_value(digit)?;

            // Multiplies the bytes after the kind, as a big-endian number, by
            // 62, and adds the digit's value.
            let mut carry = value as u16;
            for byte in bytes[1..].iter_mut().rev() {
                let acc = u16::from(*byte) * 62 + carry;
                *byte = acc as u8;
                carry = acc >> 8;
            }

            // The digits encode a number that doesn't fit in 24 bytes.
            if carry != 0 {
                return Err(ParseSecretTokenError);
            }
        }

        Self::from_bytes(bytes).ok_or(ParseSecretTokenError)
    }
}

impl error::Error for ParseSecretTokenError {}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for SecretTokenHash {
    type Sql<'a> = &'a [u8; 32];

    fn encode(&self) -> &[u8; 32] {
        self.as_bytes()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for SecretTokenHash {
    type Sql<'r> = &'r [u8; 32];

    fn decode(bytes: &[u8; 32]) -> Result<Self, sub60_sql::DecodeError> {
        Ok(Self::new(*bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [SecretTokenKind; 3] = [
        SecretTokenKind::Token,
        SecretTokenKind::CiJob,
        SecretTokenKind::Session,
    ];

    #[test]
    fn from_bytes_accepts_new_tokens() {
        for kind in KINDS {
            let token = SecretToken::new(kind, [7; 20]);
            let parsed = SecretToken::from_bytes(*token.as_bytes()).unwrap();
            assert_eq!(parsed.as_bytes(), token.as_bytes());
            assert_eq!(parsed.kind(), kind);
        }
    }

    #[test]
    fn from_bytes_rejects_changed_bytes() {
        let bytes =
            *SecretToken::new(SecretTokenKind::Token, [7; 20]).as_bytes();

        for idx in 0..bytes.len() {
            let mut changed = bytes;
            changed[idx] ^= 1;
            assert!(SecretToken::from_bytes(changed).is_none(), "byte {idx}");
        }
    }

    #[test]
    fn as_display_from_str_roundtrip() {
        let randoms = [
            [0; 20],
            [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17,
                18, 19,
            ],
            [0xff; 20],
        ];

        for kind in KINDS {
            for random in randoms {
                let token = SecretToken::new(kind, random);
                let text = token.as_display().to_string();
                assert_eq!(text.len(), SecretToken::PREFIX.len() + 34);
                let kind_digit = match kind {
                    SecretTokenKind::Token => "0",
                    SecretTokenKind::CiJob => "1",
                    SecretTokenKind::Session => "2",
                };
                assert!(
                    text.starts_with(&format!("sub60_{kind_digit}")),
                    "{text}"
                );
                let parsed = text.parse::<SecretToken>().expect("parses");
                assert_eq!(parsed.as_bytes(), token.as_bytes(), "{text}");
            }
        }
    }

    #[test]
    fn from_str_rejects_invalid_text() {
        let valid = SecretToken::new(SecretTokenKind::CiJob, [0; 20])
            .as_display()
            .to_string();
        let digits = &valid[SecretToken::PREFIX.len()..];

        let mut typo = digits.to_owned();
        let last = typo.pop().expect("digits aren't empty");
        typo.push(if last == '0' { '1' } else { '0' });

        for text in [
            // No prefix.
            digits.to_owned(),
            format!("test_{digits}"),
            // Wrong length.
            format!("sub60_{}", &digits[1..]),
            format!("sub60_{digits}0"),
            // Not base62.
            format!("sub60_{}-", &digits[1..]),
            // More than 24 bytes after the kind.
            format!("sub60_{}{}", &digits[..1], "z".repeat(33)),
            // Not a kind.
            format!("sub60_z{}", &digits[1..]),
            // Wrong checksum.
            format!("sub60_{typo}"),
        ] {
            assert!(text.parse::<SecretToken>().is_err(), "{text}");
        }
    }
}
