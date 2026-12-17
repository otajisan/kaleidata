//! JSON: an array of objects, of arrays, or of scalars, an object that holds
//! one, or one value per line (NDJSON). See ADR-0017.
//!
//! Objects inside a row become columns named by their path (`user.name`).
//! Cells are kept as text: strings unescaped, numbers and booleans exactly as
//! written (so integers beyond 2^53 keep every digit), `null` as missing, and
//! arrays (and objects nested too deeply, or empty) as their JSON text.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;

use super::header::guess_header;
use super::{Builder, RawTable, check_column_count};
use crate::error::{Error, Result};

/// Number of leading rows used to guess the header of an array of arrays.
const SNIFF_ROWS: usize = 100;

/// Most keys in the path of a column (`a.b.c` has three). Objects nested
/// deeper stay in one cell as their JSON text.
pub const MAX_JSON_PATH: usize = 8;

/// Shape of the top-level array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Objects,
    Arrays,
    Scalars,
}

/// Reads JSON into a [`RawTable`].
///
/// Supported shapes:
///
/// - An array of objects: each key becomes a column, in the order keys are
///   first seen. A key absent from a row is missing in that row. Nested
///   objects become one column per inner key, named by the path
///   (`user.name`), up to [`MAX_JSON_PATH`] keys deep.
/// - An array of arrays: like CSV records. The first array is used as the
///   header when it looks like one (see `read_delimited`).
/// - An array of scalars: one column named `value`.
/// - An object with exactly one array of objects directly inside: that array
///   (`{"total": 2, "data": [{...}, {...}]}`); the other keys are ignored.
/// - Any other object without such an array: a table of one row.
///
/// `null` elements of the array are skipped. A leading byte order mark is
/// ignored.
///
/// # Errors
///
/// - [`Error::EmptyInput`] if the input is blank, an empty array or object,
///   or an array of only empty objects or arrays.
/// - [`Error::InvalidJson`] if the input is not valid JSON.
/// - [`Error::UnsupportedJson`] for other shapes (a top-level scalar, an
///   object with several arrays of objects, or an array that mixes objects,
///   arrays and scalars).
/// - [`Error::TooManyColumns`] or [`Error::TooManyCells`] for unreasonably
///   large tables.
pub fn read_json(input: &str) -> Result<RawTable> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    if input.trim().is_empty() {
        return Err(Error::EmptyInput);
    }
    let top: &RawValue = serde_json::from_str(input).map_err(invalid_json)?;
    let elements = match top.get().chars().next() {
        Some('[') => array_elements(top)?,
        Some('{') => records_of(top)?,
        _ => {
            return Err(Error::UnsupportedJson {
                reason: "top level is a scalar",
            });
        }
    };
    read_elements(input.len(), &elements)
}

/// Reads NDJSON (JSON Lines): one JSON value per line, as the elements of the
/// array that [`read_json`] takes. Blank lines are skipped.
///
/// # Errors
///
/// As [`read_json`]; [`Error::InvalidJson`] names the line that is broken.
pub fn read_ndjson(input: &str) -> Result<RawTable> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut elements: Vec<&RawValue> = Vec::new();
    for (index, line) in input.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let element: &RawValue =
            serde_json::from_str(line).map_err(|error| Error::InvalidJson {
                line: index + 1,
                column: error.column(),
            })?;
        if element.get() != "null" {
            elements.push(element);
        }
    }
    read_elements(input.len(), &elements)
}

/// True if `input` has several lines with text and the first one is a whole
/// JSON object or array. Only for input that is not valid JSON as a whole.
pub(crate) fn looks_like_ndjson(input: &str) -> bool {
    let mut lines = input.lines().filter(|line| !line.trim().is_empty());
    let Some(first) = lines.next() else {
        return false;
    };
    first.trim_start().starts_with(['{', '['])
        && lines.next().is_some()
        && serde_json::from_str::<&RawValue>(first).is_ok()
}

/// Elements of a JSON array, without the `null` ones.
fn array_elements(array: &RawValue) -> Result<Vec<&RawValue>> {
    let mut elements: Vec<&RawValue> = serde_json::from_str(array.get()).map_err(invalid_json)?;
    elements.retain(|element| element.get() != "null");
    Ok(elements)
}

/// The rows a top-level object stands for: its only array of objects, or the
/// object itself when it has none.
fn records_of(top: &RawValue) -> Result<Vec<&RawValue>> {
    let Fields(fields) = serde_json::from_str(top.get()).map_err(invalid_json)?;
    let mut records = None;
    for (_, value) in fields {
        if !value.get().starts_with('[') {
            continue;
        }
        let elements = array_elements(value)?;
        if elements.is_empty() || !elements.iter().all(|e| e.get().starts_with('{')) {
            continue;
        }
        // Picking one of several would be a guess.
        if records.is_some() {
            return Err(Error::UnsupportedJson {
                reason: "object holds several arrays of objects",
            });
        }
        records = Some(elements);
    }
    Ok(records.unwrap_or_else(|| vec![top]))
}

fn read_elements(input_len: usize, elements: &[&RawValue]) -> Result<RawTable> {
    let mut shape = None;
    for element in elements {
        let this = match element.get().chars().next() {
            Some('{') => Shape::Objects,
            Some('[') => Shape::Arrays,
            _ => Shape::Scalars,
        };
        if shape.is_some_and(|shape| shape != this) {
            return Err(Error::UnsupportedJson {
                reason: "array mixes objects, arrays and scalars",
            });
        }
        shape = Some(this);
    }

    let table = match shape {
        None => return Err(Error::EmptyInput),
        Some(Shape::Objects) => read_objects(input_len, elements)?,
        Some(Shape::Arrays) => read_arrays(input_len, elements)?,
        Some(Shape::Scalars) => read_scalars(input_len, elements)?,
    };
    // Only empty objects or arrays: rows exist but there is nothing to show.
    if table.columns().is_empty() {
        return Err(Error::EmptyInput);
    }
    Ok(table)
}

/// One key at one place in the rows. Paths are told apart by their keys, not
/// by the joined name, so `{"a.b": 1}` and `{"a": {"b": 1}}` never mix.
#[derive(Default)]
struct Node<'a> {
    /// Nodes of the keys inside, when the value is an object.
    children: HashMap<Cow<'a, str>, usize>,
    /// Column of the values at this key that are not flattened.
    column: Option<usize>,
    /// Position of the key's last occurrence in the object being read.
    last: usize,
}

/// A column being collected from objects.
struct Leaf {
    name: String,
    node: usize,
    /// True once a row had a value that is not `null`.
    filled: bool,
}

/// Flattens objects into rows of cells; nodes and columns are shared by all rows.
struct Flattener<'a> {
    /// `nodes[0]` is the row itself.
    nodes: Vec<Node<'a>>,
    leaves: Vec<Leaf>,
    cells: Vec<Option<Cow<'a, str>>>,
}

impl<'a> Flattener<'a> {
    /// Adds the fields of `object`, which sits at `parent`, to the current
    /// row. `depth` is the number of keys in the path of its fields.
    fn add(&mut self, parent: usize, path: &str, depth: usize, object: &'a RawValue) -> Result<()> {
        let Fields(fields) = serde_json::from_str(object.get()).map_err(invalid_json)?;
        // Find the nodes first, so that of duplicate keys only the last is read.
        let mut entries = Vec::with_capacity(fields.len());
        for (position, (key, value)) in fields.into_iter().enumerate() {
            let node = self.child(parent, key.clone())?;
            if let Some(node) = self.nodes.get_mut(node) {
                node.last = position;
            }
            entries.push((node, key, value));
        }
        for (position, (node, key, value)) in entries.into_iter().enumerate() {
            if self.nodes.get(node).is_none_or(|n| n.last != position) {
                continue;
            }
            let name = if path.is_empty() {
                key
            } else {
                Cow::Owned(format!("{path}.{key}"))
            };
            if depth < MAX_JSON_PATH && is_filled_object(value) {
                self.add(node, &name, depth + 1, value)?;
            } else {
                self.set(node, &name, cell_text(value)?)?;
            }
        }
        Ok(())
    }

    /// The node of `key` inside `parent`, added if new.
    fn child(&mut self, parent: usize, key: Cow<'a, str>) -> Result<usize> {
        let next = self.nodes.len();
        let Some(node) = self.nodes.get_mut(parent) else {
            return Ok(parent);
        };
        if let Some(&child) = node.children.get(key.as_ref()) {
            return Ok(child);
        }
        // Every key leads to at least one column.
        check_column_count(node.children.len() + 1)?;
        node.children.insert(key, next);
        self.nodes.push(Node::default());
        Ok(next)
    }

    /// Sets the cell of `node` in the current row, adding its column if new.
    fn set(&mut self, node: usize, name: &str, cell: Option<Cow<'a, str>>) -> Result<()> {
        let next = self.leaves.len();
        let Some(entry) = self.nodes.get_mut(node) else {
            return Ok(());
        };
        let index = match entry.column {
            Some(index) => index,
            None => {
                check_column_count(next + 1)?;
                entry.column = Some(next);
                self.leaves.push(Leaf {
                    name: name.to_owned(),
                    node,
                    filled: false,
                });
                next
            }
        };
        if let Some(leaf) = self.leaves.get_mut(index) {
            leaf.filled |= cell.is_some();
        }
        if self.cells.len() <= index {
            self.cells.resize(index + 1, None);
        }
        if let Some(slot) = self.cells.get_mut(index) {
            *slot = cell;
        }
        Ok(())
    }

    /// False for the column of a key that is an object in some rows and
    /// `null` in the others: its inner keys already tell everything.
    fn keeps(&self, leaf: &Leaf) -> bool {
        leaf.filled
            || self
                .nodes
                .get(leaf.node)
                .is_none_or(|node| node.children.is_empty())
    }
}

/// True for an object with at least one key.
fn is_filled_object(value: &RawValue) -> bool {
    value
        .get()
        .strip_prefix('{')
        .is_some_and(|rest| !rest.trim_start().starts_with('}'))
}

fn read_objects(input_len: usize, elements: &[&RawValue]) -> Result<RawTable> {
    let mut builder = Builder::new(input_len);
    let mut rows = Flattener {
        nodes: vec![Node::default()],
        leaves: Vec::new(),
        cells: Vec::new(),
    };
    for element in elements {
        rows.cells.clear();
        rows.cells.resize(rows.leaves.len(), None);
        rows.add(0, "", 1, element)?;
        builder.push_row(rows.cells.len(), |index| rows.cells.get(index)?.as_deref())?;
    }
    let kept: Vec<bool> = rows.leaves.iter().map(|leaf| rows.keeps(leaf)).collect();
    builder.retain_columns(&kept);
    let names = rows.leaves.iter().zip(&kept).filter(|(_, kept)| **kept);
    let count = kept.iter().filter(|kept| **kept).count();
    builder.finish(names.map(|(leaf, _)| leaf.name.as_str()), count)
}

fn read_arrays(input_len: usize, elements: &[&RawValue]) -> Result<RawTable> {
    // Only the rows used to guess the header are kept; the rest go straight
    // into the builder, which enforces the cell limit.
    let sniff_len = elements.len().min(SNIFF_ROWS);
    let (head, tail) = elements.split_at(sniff_len);
    let sniffed = head
        .iter()
        .map(|element| array_row(element))
        .collect::<Result<Vec<_>>>()?;
    let sample: Vec<Vec<Option<&str>>> = sniffed
        .iter()
        .map(|row| row.iter().map(Option::as_deref).collect())
        .collect();
    let has_header = guess_header(&sample);

    let mut builder = Builder::new(input_len);
    let mut sniffed = sniffed.iter();
    let header = if has_header { sniffed.next() } else { None };
    for row in sniffed {
        builder.push_row(row.len(), |index| row.get(index)?.as_deref())?;
    }
    for element in tail {
        let row = array_row(element)?;
        builder.push_row(row.len(), |index| row.get(index)?.as_deref())?;
    }
    let header_len = header.map_or(0, Vec::len);
    let header_names = header
        .into_iter()
        .flatten()
        .map(|cell| cell.as_deref().unwrap_or(""));
    builder.finish(header_names, header_len)
}

/// Cells of one element of an array of arrays.
fn array_row(element: &RawValue) -> Result<Vec<Option<Cow<'_, str>>>> {
    let values: Vec<&RawValue> = serde_json::from_str(element.get()).map_err(invalid_json)?;
    check_column_count(values.len())?;
    values.into_iter().map(cell_text).collect()
}

fn read_scalars(input_len: usize, elements: &[&RawValue]) -> Result<RawTable> {
    let mut builder = Builder::new(input_len);
    for element in elements {
        let cell = cell_text(element)?;
        builder.push_row(1, |_| cell.as_deref())?;
    }
    builder.finish(["value"], 1)
}

/// Text of one cell: unescaped strings, literal numbers and booleans, `None`
/// for `null`, and JSON text for objects and arrays.
fn cell_text(value: &RawValue) -> Result<Option<Cow<'_, str>>> {
    let raw = value.get();
    match raw.chars().next() {
        Some('"') => {
            let Text(text) = serde_json::from_str(raw).map_err(invalid_json)?;
            Ok(Some(text))
        }
        Some('n') => Ok(None),
        _ => Ok(Some(Cow::Borrowed(raw))),
    }
}

/// Converts a serde_json error without its message, which may quote input.
fn invalid_json(error: serde_json::Error) -> Error {
    Error::InvalidJson {
        line: error.line(),
        column: error.column(),
    }
}

/// A string that borrows from the input when it has no escapes.
struct Text<'a>(Cow<'a, str>);

impl<'de> Deserialize<'de> for Text<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct TextVisitor;
        impl<'de> Visitor<'de> for TextVisitor {
            type Value = Text<'de>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }
            fn visit_borrowed_str<E>(self, v: &'de str) -> std::result::Result<Self::Value, E> {
                Ok(Text(Cow::Borrowed(v)))
            }
            fn visit_str<E>(self, v: &str) -> std::result::Result<Self::Value, E> {
                Ok(Text(Cow::Owned(v.to_owned())))
            }
            fn visit_string<E>(self, v: String) -> std::result::Result<Self::Value, E> {
                Ok(Text(Cow::Owned(v)))
            }
        }
        deserializer.deserialize_str(TextVisitor)
    }
}

/// Fields of a JSON object in document order. Duplicate keys keep the last value.
struct Fields<'a>(Vec<(Cow<'a, str>, &'a RawValue)>);

impl<'de> Deserialize<'de> for Fields<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct FieldsVisitor;
        impl<'de> Visitor<'de> for FieldsVisitor {
            type Value = Fields<'de>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut fields = Vec::with_capacity(map.size_hint().unwrap_or(0));
                while let Some(Text(key)) = map.next_key()? {
                    let value: &'de RawValue = map.next_value()?;
                    fields.push((key, value));
                }
                Ok(Fields(fields))
            }
        }
        deserializer.deserialize_map(FieldsVisitor)
    }
}
