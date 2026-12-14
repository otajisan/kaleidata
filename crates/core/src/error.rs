//! Error types of `kaleidata-core`.

/// Errors returned by `kaleidata-core`.
///
/// Messages must never include user data (file contents, column names or
/// values); see ADR-0001.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The input contained no data.
    #[error("input is empty")]
    EmptyInput,
}

/// Result type of `kaleidata-core`.
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_message_has_no_user_data() {
        assert_eq!(Error::EmptyInput.to_string(), "input is empty");
    }
}
