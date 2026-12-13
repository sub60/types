use crate::SqlType;

pub trait Encode {
    type Sql<'a>: SqlType<'a>
    where
        Self: 'a;

    fn encode(&self) -> Self::Sql<'_>;
}

/// Binds bytes as a hex-encoded string.
pub struct Hex<B>(pub B);

impl Encode for bool {
    type Sql<'a> = Self;

    fn encode(&self) -> Self {
        *self
    }
}

impl Encode for f64 {
    type Sql<'a> = Self;

    fn encode(&self) -> Self {
        *self
    }
}

impl Encode for i64 {
    type Sql<'a> = Self;

    fn encode(&self) -> Self {
        *self
    }
}

impl Encode for u32 {
    type Sql<'a> = i64;

    fn encode(&self) -> i64 {
        i64::from(*self)
    }
}

impl Encode for str {
    type Sql<'a> = &'a Self;

    fn encode(&self) -> &Self {
        self
    }
}

impl Encode for String {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self
    }
}

impl Encode for [u8] {
    type Sql<'a> = &'a Self;

    fn encode(&self) -> &Self {
        self
    }
}

impl<const N: usize> Encode for [u8; N] {
    type Sql<'a> = &'a Self;

    fn encode(&self) -> &Self {
        self
    }
}

impl Encode for Vec<u8> {
    type Sql<'a> = &'a [u8];

    fn encode(&self) -> &[u8] {
        self
    }
}

impl<T: Encode> Encode for Option<T> {
    type Sql<'a>
        = Option<T::Sql<'a>>
    where
        Self: 'a;

    fn encode(&self) -> Self::Sql<'_> {
        self.as_ref().map(T::encode)
    }
}

impl<T: Encode + ?Sized> Encode for &T {
    type Sql<'a>
        = T::Sql<'a>
    where
        Self: 'a;

    fn encode(&self) -> Self::Sql<'_> {
        (**self).encode()
    }
}

impl<B: AsRef<[u8]>> Encode for Hex<B> {
    type Sql<'a>
        = String
    where
        Self: 'a;

    fn encode(&self) -> String {
        const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

        let bytes = self.0.as_ref();

        let mut hex = String::with_capacity(bytes.len() * 2);

        for byte in bytes {
            hex.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
            hex.push(char::from(HEX_DIGITS[usize::from(byte & 0xf)]));
        }

        hex
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_encodes_bytes_as_lowercase_hex() {
        assert_eq!(Hex([0xab_u8, 0x01]).encode(), "ab01");
    }
}
