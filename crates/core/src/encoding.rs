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
/// 2. Valid UTF-8 is UTF-8.
/// 3. Valid Shift_JIS is Shift_JIS.
/// 4. Otherwise the encoding with fewer invalid byte sequences wins (UTF-8 on
///    a tie), and `has_invalid_bytes` is set.
///
/// The input must be the whole file: a character cut off at the end counts as
/// invalid. Pure ASCII and empty input are UTF-8. Runs in linear time.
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
    for (bom, encoding, little_endian) in [
        ([0xFF, 0xFE], TextEncoding::Utf16Le, true),
        ([0xFE, 0xFF], TextEncoding::Utf16Be, false),
    ] {
        if let Some(rest) = bytes.strip_prefix(&bom) {
            return DetectedEncoding {
                has_invalid_bytes: !is_valid_utf16(rest, little_endian),
                ..with_bom(encoding, 2)
            };
        }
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

/// Number of invalid UTF-8 sequences, including a sequence cut off at the end.
fn utf8_errors(mut bytes: &[u8]) -> usize {
    let mut errors = 0;
    loop {
        match std::str::from_utf8(bytes) {
            Ok(_) => return errors,
            Err(error) => {
                errors += 1;
                // `None` means an incomplete sequence that runs to the end.
                let Some(len) = error.error_len() else {
                    return errors;
                };
                bytes = bytes.get(error.valid_up_to() + len..).unwrap_or_default();
            }
        }
    }
}

/// True if `bytes` (after the byte order mark) is well-formed UTF-16: an even
/// length and no unpaired surrogates.
fn is_valid_utf16(bytes: &[u8], little_endian: bool) -> bool {
    let (pairs, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return false;
    }
    let units = pairs.iter().map(|&pair| {
        if little_endian {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        }
    });
    char::decode_utf16(units).all(|c| c.is_ok())
}

/// Number of byte sequences that are not valid Shift_JIS (code page 932),
/// including a lead byte at the very end. Only the byte structure is checked,
/// not whether a pair is assigned, so this approximates how many characters a
/// WHATWG decoder replaces; it is used for detection, not for exact counts.
fn shift_jis_errors(bytes: &[u8]) -> usize {
    let mut errors = 0;
    let mut iter = bytes.iter().copied().peekable();
    while let Some(byte) = iter.next() {
        match byte {
            0x00..=0x7F | 0xA1..=0xDF => {}
            0x81..=0x9F | 0xE0..=0xFC => match iter.peek() {
                Some(0x40..=0x7E | 0x80..=0xFC) => {
                    iter.next();
                }
                _ => errors += 1,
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
        assert_eq!(utf8_errors(&[b'a', 0xE6, 0x97]), 1);
    }

    #[test]
    fn shift_jis_error_counting() {
        // "日本" in Shift_JIS, then half-width katakana.
        assert_eq!(shift_jis_errors(&[0x93, 0xFA, 0x96, 0x7B, 0xB6]), 0);
        assert_eq!(shift_jis_errors(&[0x80, 0xA0, 0xFD]), 3);
        // Lead byte followed by an invalid trail byte.
        assert_eq!(shift_jis_errors(&[0x93, 0x20]), 1);
        // Lead byte at the very end.
        assert_eq!(shift_jis_errors(&[b'a', 0x93]), 1);
    }

    #[test]
    fn utf16_validation() {
        assert!(is_valid_utf16(&[0x41, 0x00], true));
        assert!(is_valid_utf16(&[0x00, 0x41], false));
        assert!(!is_valid_utf16(&[0x41], true), "odd length");
        // Unpaired high surrogate U+D800.
        assert!(!is_valid_utf16(&[0x00, 0xD8, 0x41, 0x00], true));
        // Surrogate pair for U+1F600.
        assert!(is_valid_utf16(&[0x3D, 0xD8, 0x00, 0xDE], true));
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
