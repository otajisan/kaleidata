//! JSON: an array of objects, of arrays, or of scalars.
//!
//! Nested JSON and NDJSON come later (M3). Cells are kept as text: strings
//! unescaped, numbers and booleans exactly as written (so integers beyond
//! 2^53 keep every digit), `null` as missing, and objects or arrays inside a
//! cell as their JSON text.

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
///   first seen. A key absent from a row is missing in that row.
/// - An array of arrays: like CSV records. The first array is used as the
///   header when it looks like one (see `read_delimited`).
/// - An array of scalars: one column named `value`.
///
/// `null` elements of the top-level array are skipped. A leading byte order
/// mark is ignored.
///
/// # Errors
///
/// - [`Error::EmptyInput`] if the input is blank, an empty array, or an array
///   of only empty objects or arrays.
/// - [`Error::InvalidJson`] if the input is not valid JSON.
/// - [`Error::UnsupportedJson`] for other shapes (a top-level object or
///   scalar, or an array that mixes objects, arrays and scalars).
/// - [`Error::TooManyColumns`] or [`Error::TooManyCells`] for unreasonably
///   large tables.
pub fn read_json(input: &str) -> Result<RawTable> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    if input.trim().is_empty() {
        return Err(Error::EmptyInput);
    }
    let top: &RawValue = serde_json::from_str(input).map_err(invalid_json)?;
    let Some('[') = top.get().chars().next() else {
        return Err(Error::UnsupportedJson {
            reason: "top level is not an array",
        });
    };
    let elements: Vec<&RawValue> = serde_json::from_str(top.get()).map_err(invalid_json)?;
    let elements: Vec<&RawValue> = elements
        .into_iter()
        .filter(|element| element.get() != "null")
        .collect();

    let mut shape = None;
    for element in &elements {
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
        Some(Shape::Objects) => read_objects(input.len(), &elements)?,
        Some(Shape::Arrays) => read_arrays(input.len(), &elements)?,
        Some(Shape::Scalars) => read_scalars(input.len(), &elements)?,
    };
    // Only empty objects or arrays: rows exist but there is nothing to show.
    if table.columns().is_empty() {
        return Err(Error::EmptyInput);
    }
    Ok(table)
}

fn read_objects(input_len: usize, elements: &[&RawValue]) -> Result<RawTable> {
    let mut builder = Builder::new(input_len);
    let mut keys: HashMap<Cow<'_, str>, usize> = HashMap::new();
    let mut names: Vec<Cow<'_, str>> = Vec::new();
    let mut cells: Vec<Option<Cow<'_, str>>> = Vec::new();
    for element in elements {
        let Fields(fields) = serde_json::from_str(element.get()).map_err(invalid_json)?;
        cells.clear();
        cells.resize(builder.width().max(names.len()), None);
        for (key, value) in fields {
            let index = match keys.get(key.as_ref()) {
                Some(&index) => index,
                None => {
                    let index = names.len();
                    check_column_count(index + 1)?;
                    keys.insert(key.clone(), index);
                    names.push(key);
                    index
                }
            };
            if cells.len() <= index {
                cells.resize(index + 1, None);
            }
            if let Some(cell) = cells.get_mut(index) {
                *cell = cell_text(value)?;
            }
        }
        builder.push_row(cells.len(), |index| cells.get(index)?.as_deref())?;
    }
    builder.finish(names.iter().map(AsRef::as_ref), names.len())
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
