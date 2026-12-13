use alloc::string::String;

/// An opaque position in a paginated list.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Cursor(String);

impl Cursor {
    /// Returns the cursor's string.
    #[inline]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Creates a cursor from its string.
    #[inline]
    pub const fn new(cursor: String) -> Self {
        Self(cursor)
    }
}
