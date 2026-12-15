use alloc::borrow::Cow;
use alloc::format;
use alloc::string::ToString;
use core::hash::Hash;
use core::ops::Deref;
use std::collections::HashSet;

/// A collection whose elements are all distinct.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(transparent)]
pub struct Unique<C>(C);

/// The error returned when an element of a collection repeats an earlier one.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("the element at index {index} repeats an earlier one")]
pub struct RepeatedElement {
    /// The index of the first element that repeats an earlier one.
    pub index: usize,
}

impl<C> Deref for Unique<C> {
    type Target = C;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T, C> Unique<C>
where
    C: Deref<Target = [T]>,
    T: Eq + Hash,
{
    pub fn try_new(collection: C) -> Result<Self, RepeatedElement> {
        let mut seen = HashSet::with_capacity(collection.len());

        match collection.iter().position(|element| !seen.insert(element)) {
            Some(index) => Err(RepeatedElement { index }),
            None => Ok(Self(collection)),
        }
    }
}

impl<T, C: Into<Self>> From<Unique<C>> for Vec<T> {
    #[inline]
    fn from(unique: Unique<C>) -> Self {
        unique.0.into()
    }
}

impl<C: IntoIterator> IntoIterator for Unique<C> {
    type Item = C::Item;
    type IntoIter = C::IntoIter;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'de, T, C> serde::Deserialize<'de> for Unique<C>
where
    C: serde::Deserialize<'de> + Deref<Target = [T]>,
    T: Eq + Hash,
{
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        Self::try_new(C::deserialize(deserializer)?)
            .map_err(serde::de::Error::custom)
    }
}

impl<C: schemars::JsonSchema> schemars::JsonSchema for Unique<C> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        format!("Unique_{}", C::schema_name()).into()
    }

    fn json_schema(
        generator: &mut schemars::SchemaGenerator,
    ) -> schemars::Schema {
        let mut schema = C::json_schema(generator);
        schema.insert("uniqueItems".to_string(), true.into());
        schema
    }
}

impl core::error::Error for RepeatedElement {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BoundedVec;

    #[test]
    fn deserialize_keeps_distinct_elements_in_order() {
        let unique =
            serde_json::from_str::<Unique<BoundedVec<u8, 2>>>("[2, 1]")
                .unwrap();
        assert_eq!(**unique, [2, 1]);
    }

    #[test]
    fn deserialize_refuses_a_repeated_element() {
        let err =
            serde_json::from_str::<Unique<BoundedVec<u8, 3>>>("[1, 2, 1]")
                .unwrap_err()
                .to_string();
        assert!(err.contains("index 2 repeats"), "{err}");
    }
}
