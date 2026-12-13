use std::collections::HashSet;

use labeldiff_domain::{Gtin, GtinError};
use serde_json::{from_value, json, to_value};

#[test]
fn validates_and_pads_all_supported_gtin_lengths() {
    // Synthetic digit sequences with check digits calculated for the fixture.
    for (original, canonical) in [
        ("01020304", "00000001020304"),
        ("10000090", "00000010000090"),
        ("001234500014", "00001234500014"),
        ("0991234567899", "00991234567899"),
        ("10012345000017", "10012345000017"),
    ] {
        let gtin: Gtin = original.parse().unwrap();
        assert_eq!(gtin.original(), original);
        assert_eq!(gtin.canonical(), canonical);
    }
}

#[test]
fn rejects_unsupported_lengths_non_digits_and_bad_checksums() {
    for (raw, error, code) in [
        ("", GtinError::InvalidLength, "invalid_gtin_length"),
        ("0102030", GtinError::InvalidLength, "invalid_gtin_length"),
        (
            "012345678901234",
            GtinError::InvalidLength,
            "invalid_gtin_length",
        ),
        ("010203A4", GtinError::NonDigit, "invalid_gtin_digit"),
        (" 1020304", GtinError::NonDigit, "invalid_gtin_digit"),
        ("12345６", GtinError::NonDigit, "invalid_gtin_digit"),
        (
            "01020305",
            GtinError::InvalidCheckDigit,
            "invalid_gtin_check_digit",
        ),
        (
            "001234500015",
            GtinError::InvalidCheckDigit,
            "invalid_gtin_check_digit",
        ),
        (
            "0991234567890",
            GtinError::InvalidCheckDigit,
            "invalid_gtin_check_digit",
        ),
        (
            "10012345000018",
            GtinError::InvalidCheckDigit,
            "invalid_gtin_check_digit",
        ),
    ] {
        assert_eq!(raw.parse::<Gtin>(), Err(error), "{raw}");
        assert_eq!(error.code(), code);
    }
}

#[test]
fn equivalent_padded_inputs_share_identity() {
    let originals = [
        "01020304",
        "000001020304",
        "0000001020304",
        "00000001020304",
    ];
    let gtins = originals.map(|raw| raw.parse::<Gtin>().unwrap());

    for (gtin, original) in gtins.iter().zip(originals) {
        assert_eq!(gtin, &gtins[0]);
        assert_eq!(gtin.original(), original);
    }
    assert_eq!(gtins.into_iter().collect::<HashSet<_>>().len(), 1);
}

#[test]
fn changing_any_single_digit_invalidates_a_fixture_gtin() {
    for original in [
        "01020304",
        "001234500014",
        "0991234567899",
        "10012345000017",
    ] {
        let mut digits = original.as_bytes().to_vec();
        for (index, digit) in original.bytes().enumerate() {
            digits[index] = b'0' + (digit - b'0' + 1) % 10;
            let modified = std::str::from_utf8(&digits).unwrap();
            assert_eq!(
                modified.parse::<Gtin>(),
                Err(GtinError::InvalidCheckDigit),
                "{modified}"
            );
            digits[index] = digit;
        }
    }
}

#[test]
fn serde_preserves_the_original_digits_and_checks_input() {
    let raw = json!("001234500014");
    let gtin: Gtin = from_value(raw.clone()).unwrap();

    assert_eq!(gtin.original(), "001234500014");
    assert_eq!(to_value(gtin).unwrap(), raw);
    assert!(from_value::<Gtin>(json!("001234500015")).is_err());
    assert!(from_value::<Gtin>(json!(1234500014)).is_err());
}
