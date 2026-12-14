//! Detecting the character encoding of input bytes (ADR-0006).
//!
//! The core only detects the encoding. Callers convert the bytes to text with
//! the platform decoder (`TextDecoder` in the browser, `encoding_rs` natively),
//! which keeps conversion tables out of the WASM bundle.

use serde::{Deserialize, Serialize};

/// Character encodings the core can detect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum TextEncoding {
    /// UTF-8, with or without a byte order mark.
    #[serde(rename = "utf-8")]
    Utf8,
    /// Shift_JIS, including the Windows extensions (code page 932).
    #[serde(rename = "shift_jis")]
    ShiftJis,
    /// UTF-16 little endian; detected only from its byte order mark.
    #[serde(rename = "utf-16le")]
    Utf16Le,
    /// UTF-16 big endian; detected only from its byte order mark.
    #[serde(rename = "utf-16be")]
    Utf16Be,
}

impl TextEncoding {
    /// Label of the encoding in the WHATWG Encoding Standard, as accepted by
    /// `TextDecoder` and `encoding_rs::Encoding::for_label`.
    pub fn label(self) -> &'static str {
        match self {
            TextEncoding::Utf8 => "utf-8",
            TextEncoding::ShiftJis => "shift_jis",
            TextEncoding::Utf16Le => "utf-16le",
            TextEncoding::Utf16Be => "utf-16be",
        }
    }
}

/// Result of [`detect_encoding`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedEncoding {
    /// Detected encoding.
    pub encoding: TextEncoding,
    /// Length of the byte order mark at the start of the input (0 if none).
    pub bom_len: usize,
    /// True if some bytes are not valid in the detected encoding. Decoders
    /// replace them with U+FFFD; the UI may warn that some characters were lost.
    pub has_invalid_bytes: bool,
}

/// Detects the character encoding of `bytes`.
///
/// 1. A byte order mark decides (UTF-8, UTF-16LE, UTF-16BE).
/// 2. Valid UTF-8 is UTF-8. A character cut off at the very end is allowed.
/// 3. Valid Shift_JIS is Shift_JIS.
/// 4. Otherwise the encoding with fewer invalid byte sequences wins (UTF-8 on
///    a tie), and `has_invalid_bytes` is set.
///
/// Pure ASCII and empty input are UTF-8. Runs in linear time.
pub fn detect_encoding(bytes: &[u8]) -> DetectedEncoding {
    let with_bom = |encoding, bom_len| DetectedEncoding {
        encoding,
        bom_len,
        has_invalid_bytes: false,
    };
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let rest = bytes.get(3..).unwrap_or_default();
        return DetectedEncoding {
            has_invalid_bytes: utf8_errors(rest) > 0,
            ..with_bom(TextEncoding::Utf8, 3)
        };
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return with_bom(TextEncoding::Utf16Le, 2);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return with_bom(TextEncoding::Utf16Be, 2);
    }

    let utf8 = utf8_errors(bytes);
    if utf8 == 0 {
        return with_bom(TextEncoding::Utf8, 0);
    }
    let shift_jis = shift_jis_errors(bytes);
    let (encoding, errors) = if shift_jis < utf8 {
        (TextEncoding::ShiftJis, shift_jis)
    } else {
        (TextEncoding::Utf8, utf8)
    };
    DetectedEncoding {
        encoding,
        bom_len: 0,
        has_invalid_bytes: errors > 0,
    }
}

/// Number of invalid UTF-8 sequences. An incomplete sequence at the very end
/// is not counted (the input may have been cut off).
fn utf8_errors(mut bytes: &[u8]) -> usize {
    let mut errors = 0;
    loop {
        match std::str::from_utf8(bytes) {
            Ok(_) => return errors,
            Err(error) => match error.error_len() {
                None => return errors,
                Some(len) => {
                    errors += 1;
                    bytes = bytes.get(error.valid_up_to() + len..).unwrap_or_default();
                }
            },
        }
    }
}

/// Number of byte sequences that are not valid Shift_JIS (code page 932).
/// Only the byte structure is checked, not whether a pair is assigned. A lead
/// byte at the very end is not counted.
fn shift_jis_errors(bytes: &[u8]) -> usize {
    let mut errors = 0;
    let mut iter = bytes.iter().copied().peekable();
    while let Some(byte) = iter.next() {
        match byte {
            0x00..=0x7F | 0xA1..=0xDF => {}
            0x81..=0x9F | 0xE0..=0xFC => match iter.peek() {
                None => {}
                Some(0x40..=0x7E | 0x80..=0xFC) => {
                    iter.next();
                }
                Some(_) => errors += 1,
            },
            _ => errors += 1,
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_error_counting() {
        assert_eq!(utf8_errors(b"abc"), 0);
        assert_eq!(utf8_errors("日本".as_bytes()), 0);
        assert_eq!(utf8_errors(&[b'a', 0xFF, b'b', 0xFE]), 2);
        // Cut off in the middle of a three-byte character.
        assert_eq!(utf8_errors(&[b'a', 0xE6, 0x97]), 0);
    }

    #[test]
    fn shift_jis_error_counting() {
        // "日本" in Shift_JIS, then half-width katakana.
        assert_eq!(shift_jis_errors(&[0x93, 0xFA, 0x96, 0x7B, 0xB6]), 0);
        assert_eq!(shift_jis_errors(&[0x80, 0xA0, 0xFD]), 3);
        // Lead byte followed by an invalid trail byte.
        assert_eq!(shift_jis_errors(&[0x93, 0x20]), 1);
        // Lead byte at the very end.
        assert_eq!(shift_jis_errors(&[b'a', 0x93]), 0);
    }

    #[test]
    fn labels_match_serde_names() {
        for encoding in [
            TextEncoding::Utf8,
            TextEncoding::ShiftJis,
            TextEncoding::Utf16Le,
            TextEncoding::Utf16Be,
        ] {
            let json = serde_json::to_string(&encoding).expect("serializable");
            assert_eq!(json, format!("\"{}\"", encoding.label()));
        }
    }
}
