//! Character encoding detection (ADR-0006).

use kaleidata_core::{DetectedEncoding, TextEncoding, detect_encoding};
use proptest::prelude::*;

fn clean(encoding: TextEncoding, bom_len: usize) -> DetectedEncoding {
    DetectedEncoding {
        encoding,
        bom_len,
        has_invalid_bytes: false,
    }
}

#[test]
fn detects_utf8_with_and_without_bom() {
    let with_bom = include_bytes!("../../../fixtures/encoding/utf8_bom.csv");
    assert_eq!(detect_encoding(with_bom), clean(TextEncoding::Utf8, 3));
    assert_eq!(
        detect_encoding("地域,数量\n関東,12\n".as_bytes()),
        clean(TextEncoding::Utf8, 0)
    );
}

#[test]
fn detects_shift_jis_fixture() {
    let bytes = include_bytes!("../../../fixtures/encoding/shift_jis.csv");
    assert_eq!(detect_encoding(bytes), clean(TextEncoding::ShiftJis, 0));
}

#[test]
fn detects_utf16_from_bom() {
    let bytes = include_bytes!("../../../fixtures/encoding/utf16le.tsv");
    assert_eq!(detect_encoding(bytes), clean(TextEncoding::Utf16Le, 2));
    assert_eq!(
        detect_encoding(&[0xFE, 0xFF, 0x00, 0x41]),
        clean(TextEncoding::Utf16Be, 2)
    );
}

#[test]
fn ascii_and_empty_input_are_utf8() {
    assert_eq!(detect_encoding(b""), clean(TextEncoding::Utf8, 0));
    assert_eq!(detect_encoding(b"a,b\n1,2\n"), clean(TextEncoding::Utf8, 0));
}

#[test]
fn short_shift_jis_input() {
    // "日本" in Shift_JIS is not valid UTF-8.
    assert_eq!(
        detect_encoding(&[0x93, 0xFA, 0x96, 0x7B]),
        clean(TextEncoding::ShiftJis, 0)
    );
    // Half-width katakana "ｱ" alone.
    assert_eq!(detect_encoding(&[0xB1]), clean(TextEncoding::ShiftJis, 0));
}

#[test]
fn utf8_with_a_stray_byte_stays_utf8() {
    let mut bytes = "地域,数量\n関東,12\n関西,7\n".as_bytes().to_vec();
    bytes.push(0xFF);
    let detected = detect_encoding(&bytes);
    assert_eq!(detected.encoding, TextEncoding::Utf8);
    assert!(detected.has_invalid_bytes);
}

#[test]
fn shift_jis_with_a_stray_byte_stays_shift_jis() {
    let mut bytes = include_bytes!("../../../fixtures/encoding/shift_jis.csv").to_vec();
    bytes.push(0xFF);
    let detected = detect_encoding(&bytes);
    assert_eq!(detected.encoding, TextEncoding::ShiftJis);
    assert!(detected.has_invalid_bytes);
}

#[test]
fn shift_jis_ending_with_one_half_width_katakana() {
    // 0xDD ("ﾝ") is also a UTF-8 lead byte; at the end it must not pass as a
    // cut-off UTF-8 character.
    assert_eq!(
        detect_encoding(b"a,b\n1,\xDD"),
        clean(TextEncoding::ShiftJis, 0)
    );
}

#[test]
fn malformed_utf16_is_reported() {
    let odd = detect_encoding(&[0xFF, 0xFE, 0x41]);
    assert_eq!(odd.encoding, TextEncoding::Utf16Le);
    assert!(odd.has_invalid_bytes);
    let unpaired = detect_encoding(&[0xFE, 0xFF, 0xD8, 0x00, 0x00, 0x41]);
    assert_eq!(unpaired.encoding, TextEncoding::Utf16Be);
    assert!(unpaired.has_invalid_bytes);
}

#[test]
fn bytes_invalid_in_both_are_reported() {
    let detected = detect_encoding(&[0xFF, 0xFD, 0x80]);
    assert_eq!(detected.encoding, TextEncoding::Utf8);
    assert!(detected.has_invalid_bytes);
}

#[test]
fn serializes_with_whatwg_labels() {
    let json = serde_json::to_value(clean(TextEncoding::ShiftJis, 0)).expect("serializable");
    assert_eq!(
        json,
        serde_json::json!({ "encoding": "shift_jis", "bom_len": 0, "has_invalid_bytes": false })
    );
}

proptest! {
    #[test]
    fn never_panics_on_arbitrary_bytes(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let detected = detect_encoding(&bytes);
        prop_assert!(detected.bom_len <= bytes.len());
    }

    #[test]
    fn valid_utf8_is_always_utf8(text in any::<String>()) {
        let detected = detect_encoding(text.as_bytes());
        prop_assert_eq!(detected.encoding, TextEncoding::Utf8);
        prop_assert!(!detected.has_invalid_bytes);
    }
}
