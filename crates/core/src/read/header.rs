//! Guessing whether the first record of a table is a header.

/// Guesses whether the first record is a header.
///
/// A column whose other values are all numeric votes "header" if its first
/// cell is text, and "no header" if its first cell is numeric. Without such
/// columns (all text), the first record is a header if its cells are all
/// non-empty, non-numeric and distinct. Missing cells (`None`) count as empty,
/// and an empty first record is never a header.
pub(super) fn guess_header(sample: &[Vec<Option<&str>>]) -> bool {
    let Some((first, rest)) = sample.split_first() else {
        return false;
    };
    if first.is_empty() {
        return false;
    }
    let mut votes = 0i32;
    let mut decided = false;
    for (index, head) in first
        .iter()
        .map(|cell| cell.unwrap_or("").trim())
        .enumerate()
    {
        let mut values = rest
            .iter()
            .filter_map(|record| record.get(index).copied().flatten())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .peekable();
        if values.peek().is_none() || !values.all(looks_numeric) {
            continue;
        }
        decided = true;
        if looks_numeric(head) {
            votes -= 1;
        } else if !head.is_empty() {
            votes += 1;
        }
    }
    if decided {
        return votes > 0;
    }
    let mut seen = std::collections::HashSet::new();
    first
        .iter()
        .map(|cell| cell.unwrap_or("").trim())
        .all(|head| !head.is_empty() && !looks_numeric(head) && seen.insert(head))
}

/// True for plain decimal numbers such as `12`, `-3.5`, `1e3` or `1,234`.
/// Words that `f64` parses (`inf`, `NaN`) do not count.
pub(super) fn looks_numeric(text: &str) -> bool {
    let text = text.trim();
    if !text.bytes().any(|b| b.is_ascii_digit()) {
        return false;
    }
    if !text
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E' | b','))
    {
        return false;
    }
    text.replace(',', "").parse::<f64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_detection() {
        for yes in ["0", "-1.5", "+2", "1e3", "1,234", " 7 "] {
            assert!(looks_numeric(yes), "{yes}");
        }
        for no in ["", "abc", "inf", "NaN", "1-2-3", "2024-01-01", "１２"] {
            assert!(!looks_numeric(no), "{no}");
        }
    }

    #[test]
    fn numeric_column_with_text_head_is_a_header() {
        let rows = vec![
            vec![Some("name"), Some("score")],
            vec![Some("a"), Some("1")],
            vec![Some("b"), None],
        ];
        assert!(guess_header(&rows));
    }

    #[test]
    fn empty_first_record_is_not_a_header() {
        let rows = vec![vec![], vec![Some("1"), Some("2")]];
        assert!(!guess_header(&rows));
    }

    #[test]
    fn missing_head_cells_count_as_empty() {
        let rows = vec![vec![None, Some("x")], vec![Some("a"), Some("b")]];
        assert!(!guess_header(&rows));
    }
}
