use core::str::FromStr;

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
#[serde(rename_all = "UPPERCASE")]
pub enum Currency {
    Usd,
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
pub struct Money {
    pub currency: Currency,
    /// The amount in the currency's smallest unit (e.g. cents for USD).
    pub amount: u64,
}

/// The error returned when parsing text that isn't a [`Currency`]'s code.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("unknown currency")]
pub struct CurrencyFromStrError;

impl Currency {
    /// Returns the currency's [ISO 4217] code.
    ///
    /// [ISO 4217]: https://en.wikipedia.org/wiki/ISO_4217
    pub const fn iso_code(self) -> &'static str {
        match self {
            Self::Usd => "USD",
        }
    }
}

impl FromStr for Currency {
    type Err = CurrencyFromStrError;

    fn from_str(iso_code: &str) -> Result<Self, Self::Err> {
        [Self::Usd]
            .into_iter()
            .find(|currency| currency.iso_code() == iso_code)
            .ok_or(CurrencyFromStrError)
    }
}

impl core::error::Error for CurrencyFromStrError {}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for Currency {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self.iso_code()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for Currency {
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
    fn currency_round_trips() {
        assert_eq!(serde_json::to_value(Currency::Usd).unwrap(), "USD");
        assert_eq!("USD".parse::<Currency>(), Ok(Currency::Usd));
    }

    #[test]
    fn unknown_codes_dont_parse() {
        assert_eq!("EUR".parse::<Currency>(), Err(CurrencyFromStrError));
        assert_eq!("usd".parse::<Currency>(), Err(CurrencyFromStrError));
    }
}
