use alloc::borrow::Cow;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::ops::Deref;
use core::str::FromStr;

use at_types::{HandleError, HandleStr};
use smol_str::SmolStr;

/// The reference pattern from https://atproto.com/specs/handle.
const AT_PROTO_HANDLE_PATTERN: &str = concat!(
    r"^([a-zA-Z0-9]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?\.)+",
    r"[a-zA-Z]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?$",
);

/// The type representing the name of an account.
///
///
/// A name without dots must start with an ASCII letter or digit and may contain
/// only ASCII letters, digits, hyphens and underscores. Name with dots must
/// follow the [AT Protocol handle syntax]. Both forms can only be up to
/// [`MAX_LEN`](Self::MAX_LEN) bytes long.
///
/// Names keep the casing they were created with (e.g. `NixOS`). Two names that
/// only differ in casing are considered equal as far as [`PartialEq`] and
/// [`Hash`] are concerned.
///
/// [AT Protocol handle syntax]: https://atproto.com/specs/handle
#[derive(
    Debug, Clone, serde_with::SerializeDisplay, serde_with::DeserializeFromStr,
)]
pub struct AccountName(SmolStr);

/// The type of error that can occur when parsing a string into a
/// [`AccountName`].
#[derive(
    Debug,
    PartialEq,
    Eq,
    derive_more::Display,
    cauchy::Error,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(tag = "code", content = "details", rename_all = "snake_case")]
pub enum AccountNameFromStrError {
    /// The string was empty.
    #[display("Account name cannot be empty")]
    Empty,

    /// The account name exceeds [`AccountName::MAX_LEN`] bytes.
    #[display(
        "Account name cannot be longer than {} characters",
        AccountName::MAX_LEN
    )]
    TooLong,

    /// The account name starts with `-` or `_`.
    #[display(
        "Account name must start with a letter or a digit, not '{character}'"
    )]
    InvalidFirstCharacter {
        /// The first character.
        character: char,
    },

    /// The account name contains an invalid character at the given offset.
    #[display(
        "Account name contains an invalid character at offset {offset}: \
         '{character}'"
    )]
    InvalidCharacter {
        /// The invalid character.
        character: char,

        /// The byte offset of the invalid character.
        offset: u8,
    },

    /// The handle has an empty label at the given byte offset.
    #[display("Account handle contains an empty label at offset {offset}")]
    EmptyLabel { offset: u8 },

    /// The label at the given byte offset exceeds the length limit.
    #[display(
        "Account handle label at offset {offset} exceeds {maximum} bytes"
    )]
    LabelTooLong { offset: u8, maximum: u8, actual: u8 },

    /// A label starts or ends with the hyphen at the given byte offset.
    #[display(
        "Account handle label starts or ends with '-' at offset {offset}"
    )]
    BoundaryHyphen { offset: u8 },

    /// The final label must start with an ASCII letter.
    #[display("Top-level domain must start with a letter, not '{character}'")]
    InvalidTldStart { character: char, offset: u8 },

    /// The handle failed a check without a more specific error code.
    #[display("Invalid AT Protocol handle")]
    InvalidHandle,

    /// The account name is one of the [reserved](AccountName::RESERVED) names.
    #[display("Account name '{_0}' is reserved")]
    Reserved(#[schemars(with = "String")] SmolStr),
}

impl AccountName {
    /// The maximum length of an account name, in bytes.
    pub const MAX_LEN: usize = 64;

    /// The list of reserved account names.
    pub const RESERVED: &[&str] = &[
        "about",
        "account",
        "accounts",
        "admin",
        "api",
        "app",
        "apps",
        "auth",
        "billing",
        "blog",
        "cache",
        "caches",
        "careers",
        "changelog",
        "community",
        "contact",
        "dashboard",
        "docs",
        "download",
        "downloads",
        "enterprise",
        "explore",
        "faq",
        "features",
        "feedback",
        "help",
        "home",
        "invite",
        "invites",
        "jobs",
        "join",
        "legal",
        "login",
        "logout",
        "new",
        "news",
        "notifications",
        "org",
        "organization",
        "organizations",
        "orgs",
        "pricing",
        "privacy",
        "profile",
        "register",
        "search",
        "security",
        "settings",
        "sign-in",
        "sign-out",
        "signin",
        "signout",
        "signup",
        "staff",
        "status",
        "support",
        "team",
        "teams",
        "terms",
        "user",
        "users",
    ];

    fn validate(s: &str) -> Result<(), AccountNameFromStrError> {
        if s.is_empty() {
            return Err(AccountNameFromStrError::Empty);
        }

        if s.len() > Self::MAX_LEN {
            return Err(AccountNameFromStrError::TooLong);
        }

        if s.contains('.') {
            <&HandleStr>::try_from(s)?;
        } else {
            Self::validate_dotless_name(s)?;
        }

        let is_reserved = Self::RESERVED
            .binary_search_by(|reserved| {
                reserved.bytes().cmp(s.bytes().map(|b| b.to_ascii_lowercase()))
            })
            .is_ok();

        if is_reserved {
            return Err(AccountNameFromStrError::Reserved(SmolStr::new(s)));
        }

        Ok(())
    }

    fn validate_dotless_name(s: &str) -> Result<(), AccountNameFromStrError> {
        if let Some(character @ ('-' | '_')) = s.chars().next() {
            return Err(AccountNameFromStrError::InvalidFirstCharacter {
                character,
            });
        }

        for (offset, character) in s.char_indices() {
            if !character.is_ascii_alphanumeric()
                && character != '-'
                && character != '_'
            {
                return Err(AccountNameFromStrError::InvalidCharacter {
                    character,
                    offset: offset as u8,
                });
            }
        }

        Ok(())
    }
}

impl PartialEq for AccountName {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for AccountName {}

impl Hash for AccountName {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Must be consistent with `PartialEq`, so names that only differ in
        // casing must hash the same.
        for byte in self.0.bytes() {
            state.write_u8(byte.to_ascii_lowercase());
        }
        // Delimit the name like `str`'s `Hash` impl does, so that hashing a
        // tuple of names doesn't depend on where one ends and the next starts.
        state.write_u8(0xff);
    }
}

impl fmt::Display for AccountName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for AccountName {
    type Err = AccountNameFromStrError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::validate(s)?;
        Ok(Self(SmolStr::new(s)))
    }
}

impl TryFrom<&str> for AccountName {
    type Error = <Self as FromStr>::Err;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl Deref for AccountName {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl schemars::JsonSchema for AccountName {
    fn schema_name() -> Cow<'static, str> {
        "AccountName".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "minLength": 1,
            "maxLength": Self::MAX_LEN,
            "oneOf": [
                { "pattern": "^[A-Za-z0-9][A-Za-z0-9_-]*$" },
                { "pattern": AT_PROTO_HANDLE_PATTERN },
            ],
        })
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for AccountName {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for AccountName {
    type Sql<'r> = &'r str;

    fn decode(text: &str) -> Result<Self, sub60_sql::DecodeError> {
        text.parse().map_err(|error| {
            sub60_sql::DecodeError::new::<Self>(text).with_source(error)
        })
    }
}

impl From<HandleError> for AccountNameFromStrError {
    fn from(error: HandleError) -> Self {
        match error {
            HandleError::TooLong { .. } => Self::TooLong,
            HandleError::EmptyLabel { position } => {
                Self::EmptyLabel { offset: position as u8 }
            },
            HandleError::LabelTooLong { position, maximum, actual } => {
                Self::LabelTooLong {
                    offset: position as u8,
                    maximum: maximum as u8,
                    actual: actual as u8,
                }
            },
            HandleError::BoundaryHyphen { position } => {
                Self::BoundaryHyphen { offset: position as u8 }
            },
            HandleError::Character { character, position } => {
                Self::InvalidCharacter { character, offset: position as u8 }
            },
            HandleError::TldStart { character, position } => {
                Self::InvalidTldStart { character, offset: position as u8 }
            },
            _ => Self::InvalidHandle,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::hash::DefaultHasher;

    use regex_lite::Regex;

    use super::*;

    fn name(s: &str) -> AccountName {
        s.parse().unwrap()
    }

    fn hash_of(value: &impl Hash) -> u64 {
        let mut hasher = DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    #[test]
    fn must_start_with_letter_or_digit() {
        for s in ["-", "_", "-foo", "_foo"] {
            assert_eq!(
                s.parse::<AccountName>().unwrap_err(),
                AccountNameFromStrError::InvalidFirstCharacter {
                    character: s.chars().next().unwrap(),
                },
                "{s}",
            );
        }
    }

    #[test]
    fn can_contain_dash_and_underscore_after_first_character() {
        for s in ["a-", "a_", "foo-bar_baz", "0foo"] {
            assert!(s.parse::<AccountName>().is_ok(), "{s}");
        }
    }

    #[test]
    fn cannot_be_reserved() {
        for s in ["login", "Settings", "API", "sign-in", "Sign-In"] {
            assert_eq!(
                s.parse::<AccountName>().unwrap_err(),
                AccountNameFromStrError::Reserved(s.into()),
                "{s}",
            );
        }
    }

    #[test]
    fn reserved_names_are_lowercase_and_sorted() {
        let names = AccountName::RESERVED;
        assert!(names.iter().all(|name| *name == name.to_ascii_lowercase()));
        assert!(names.is_sorted(), "{names:?}");
    }

    #[test]
    fn keeps_casing() {
        assert_eq!(name("NixOS").to_string(), "NixOS");
    }

    #[test]
    fn eq_ignores_case() {
        assert_eq!(name("NixOS"), name("nixos"));
        assert_eq!(name("NixOS"), name("NIXOS"));
        assert_ne!(name("NixOS"), name("nixos-2"));
    }

    #[test]
    fn hash_ignores_case() {
        let names = HashSet::from([name("NixOS")]);
        assert!(names.contains(&name("nixos")));
        assert!(!names.contains(&name("nixos-2")));
    }

    #[test]
    fn hash_delimits_names() {
        assert_ne!(
            hash_of(&(name("ab"), name("c"))),
            hash_of(&(name("a"), name("bc"))),
        );
    }

    #[test]
    fn handles_preserve_case_and_compare_ignoring_case() {
        let handle = name("Cache.Example.Org");

        assert_eq!(handle.to_string(), "Cache.Example.Org");
        assert_eq!(handle, name("cache.example.org"));
        assert_eq!(hash_of(&handle), hash_of(&name("CACHE.EXAMPLE.ORG")));
    }

    #[test]
    fn handle_errors_identify_the_offending_label_or_character() {
        use AccountNameFromStrError as Error;

        for (s, expected) in [
            ("a..dev", Error::EmptyLabel { offset: 2 }),
            ("a.-b.dev", Error::BoundaryHyphen { offset: 2 }),
            ("foo-.dev", Error::BoundaryHyphen { offset: 3 }),
            (
                "my_account.dev",
                Error::InvalidCharacter { character: '_', offset: 2 },
            ),
            ("a.1dev", Error::InvalidTldStart { character: '1', offset: 2 }),
        ] {
            assert_eq!(s.parse::<AccountName>(), Err(expected), "{s}");
        }
    }

    #[test]
    fn both_name_formats_share_the_same_length_limit() {
        for mut s in [
            "a".repeat(AccountName::MAX_LEN),
            format!("{}.dev", "a".repeat(AccountName::MAX_LEN - 4)),
        ] {
            assert!(s.parse::<AccountName>().is_ok(), "{s}");

            s.push('a');
            assert_eq!(
                s.parse::<AccountName>(),
                Err(AccountNameFromStrError::TooLong),
                "{s}",
            );
        }
    }

    #[test]
    fn schema_matches_the_parser_for_both_name_formats() {
        let schema =
            serde_json::Value::from(schemars::schema_for!(AccountName));
        assert_eq!(schema["type"], "string");
        assert_eq!(schema["minLength"], 1);
        assert_eq!(schema["maxLength"], AccountName::MAX_LEN);

        let patterns: Vec<_> = schema["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|branch| {
                Regex::new(branch["pattern"].as_str().unwrap()).unwrap()
            })
            .collect();
        assert_eq!(patterns.len(), 2);

        let check = |s: &str, valid: bool| {
            let matches = patterns.iter().filter(|re| re.is_match(s)).count();

            assert_eq!(matches, usize::from(valid), "schema: {s:?}");
            assert_eq!(
                s.parse::<AccountName>().is_ok(),
                valid,
                "parser: {s:?}"
            );
        };

        for s in [
            "a",
            "my_account",
            "0-",
            "a.b",
            "noib3.dev",
            "a-b.c.d",
            "8.XN--test",
            "Cache.Example.Org",
        ] {
            check(s, true);
        }
        for s in [
            "",
            "_foo",
            "a!",
            ".dev",
            "foo.",
            "a..b",
            "my_account.dev",
            "-a.b",
            "a.b-",
            "127.0.0.1",
            "a.1com",
            "café.dev",
            "a.b\n",
        ] {
            check(s, false);
        }
    }
}
