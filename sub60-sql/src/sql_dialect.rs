pub trait SqlDialect {
    /// Pushes the placeholder of the parameter at the zero-based `index`.
    fn push_placeholder(sql: &mut String, index: usize);
}
