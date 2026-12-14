//! Text column stored in one contiguous buffer (ADR-0005).

/// A column of text cells, stored as one string buffer plus end offsets.
///
/// This avoids one heap allocation per cell. A cell is either present (possibly
/// the empty string) or missing.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct TextColumn {
    data: String,
    ends: Vec<usize>,
    present: Vec<bool>,
}

impl TextColumn {
    /// Creates an empty column.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a column of `len` missing cells.
    pub fn missing(len: usize) -> Self {
        Self {
            data: String::new(),
            ends: vec![0; len],
            present: vec![false; len],
        }
    }

    /// Appends a cell; `None` means missing.
    pub fn push(&mut self, value: Option<&str>) {
        if let Some(text) = value {
            self.data.push_str(text);
        }
        self.ends.push(self.data.len());
        self.present.push(value.is_some());
    }

    /// Number of cells, including missing ones.
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    /// Returns true if the column has no cells.
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// Returns the cell at `index`, or `None` if it is missing or out of range.
    pub fn get(&self, index: usize) -> Option<&str> {
        if !*self.present.get(index)? {
            return None;
        }
        let end = *self.ends.get(index)?;
        let start = match index.checked_sub(1) {
            Some(prev) => *self.ends.get(prev)?,
            None => 0,
        };
        self.data.get(start..end)
    }

    /// Iterates over the cells in order; missing cells are `None`.
    pub fn iter(&self) -> impl Iterator<Item = Option<&str>> + '_ {
        (0..self.len()).map(|i| self.get(i))
    }
}

impl<'a> FromIterator<Option<&'a str>> for TextColumn {
    fn from_iter<I: IntoIterator<Item = Option<&'a str>>>(iter: I) -> Self {
        let mut column = TextColumn::new();
        for value in iter {
            column.push(value);
        }
        column
    }
}

// Hand-written so that cell values never appear in debug output (ADR-0001).
impl std::fmt::Debug for TextColumn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TextColumn(<{} values redacted>)", self.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_present_empty_and_missing_cells() {
        let mut column = TextColumn::new();
        column.push(Some("abc"));
        column.push(None);
        column.push(Some(""));
        column.push(Some("日本"));
        assert_eq!(column.len(), 4);
        assert_eq!(
            column.iter().collect::<Vec<_>>(),
            vec![Some("abc"), None, Some(""), Some("日本")]
        );
        assert_eq!(column.get(4), None);
    }

    #[test]
    fn missing_creates_all_missing_cells() {
        let mut column = TextColumn::missing(2);
        column.push(Some("x"));
        assert_eq!(
            column.iter().collect::<Vec<_>>(),
            vec![None, None, Some("x")]
        );
    }

    #[test]
    fn debug_hides_values() {
        let mut column = TextColumn::new();
        column.push(Some("secret"));
        let debug = format!("{column:?}");
        assert!(!debug.contains("secret"));
    }
}
