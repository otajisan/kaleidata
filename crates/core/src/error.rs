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
    /// The input has more columns than this crate accepts.
    #[error("input has more than {limit} columns")]
    TooManyColumns {
        /// Maximum number of columns.
        limit: usize,
    },
    /// The input would produce more cells than its size justifies.
    #[error("input would produce more than {limit} cells")]
    TooManyCells {
        /// Maximum number of cells for this input.
        limit: usize,
    },
    /// The parser rejected a record.
    #[error("malformed record at line {line}")]
    MalformedRecord {
        /// 1-based line number, or 0 if unknown.
        line: u64,
    },
    /// The input is not valid JSON.
    #[error("invalid JSON at line {line}, column {column}")]
    InvalidJson {
        /// 1-based line number, or 0 if unknown.
        line: usize,
        /// 1-based column number, or 0 if unknown.
        column: usize,
    },
    /// The JSON is valid but its shape cannot be read as a table.
    #[error("unsupported JSON: {reason}")]
    UnsupportedJson {
        /// Fixed description of the shape; never contains user data.
        reason: &'static str,
    },
    /// A `ChartSpec` uses a format version this crate does not understand.
    #[error("unsupported ChartSpec version {version}")]
    UnsupportedSpecVersion {
        /// Version found in the spec.
        version: u32,
    },
    /// A `ChartSpec` is internally inconsistent.
    #[error("invalid ChartSpec: {reason}")]
    InvalidSpec {
        /// Fixed description of the problem; never contains user data.
        reason: &'static str,
    },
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
