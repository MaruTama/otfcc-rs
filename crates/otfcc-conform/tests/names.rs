//! Rules of the `name` chapter about what the strings hold: each fails on
//! a font broken in the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use otfcc_conform::Outcome;
use support::*;

const NONE: [&str; 0] = [];

/// What a font breaks that has `extra` on top of the names every font has.
fn breaks(extra: &[Name]) -> Vec<&'static str> {
    let mut records = good_names();
    records.extend_from_slice(extra);
    records.sort_by_key(|record| (record.0, record.1, record.2, record.3));
    truetype_breaks(b"name", |table| *table = name(0, &records, None))
}

fn windows(id: u16, text: &str) -> Name {
    (3, 1, 0x409, id, utf16(text))
}

fn macintosh(id: u16, text: &str) -> Name {
    (1, 0, 0, id, text.as_bytes().to_vec())
}

#[test]
fn a_language_tag_of_odd_length_fails() {
    let records = [(0, 3, 0x8000, 1, utf16("A"))];
    assert_eq!(
        truetype_breaks(b"name", |table| *table =
            name_tagged(&records, &[vec![0, 0x65, 0]])),
        ["name/language-tag-utf16"]
    );
}

#[test]
fn a_language_tag_in_utf16_passes() {
    let records = [(0, 3, 0x8000, 1, utf16("A"))];
    assert_eq!(
        truetype_breaks(b"name", |table| *table =
            name_tagged(&records, &[utf16("en")])),
        NONE
    );
}

#[test]
fn a_language_tag_past_the_end_of_the_table_is_undecided() {
    let records = [(0, 3, 0x8000, 1, utf16("A"))];
    let mut tables = truetype();
    let mut names = name_tagged(&records, &[utf16("en")]);
    put_u16(&mut names, 6 + 12 + 2, 400);
    *table(&mut tables, b"name") = names;
    assert!(matches!(
        outcome(&truetype_font(tables), "name/language-tag-utf16"),
        Outcome::Undecided(_)
    ));
}

#[test]
fn a_version_string_without_the_pattern_fails() {
    for text in ["1.000", "Version1.0", "Ver 1.0", "Version x 1.0"] {
        assert_eq!(
            breaks(&[windows(5, text)]),
            ["name/version-string"],
            "{text}"
        );
    }
}

#[test]
fn a_version_string_with_the_pattern_passes() {
    for text in ["Version 1.0", "version 2.105;hotconv", "VERSION 10.5 beta"] {
        assert_eq!(breaks(&[windows(5, text)]), NONE, "{text}");
    }
    assert_eq!(breaks(&[macintosh(5, "Version 1.0")]), NONE);
}

#[test]
fn a_macintosh_version_string_without_the_pattern_fails() {
    assert_eq!(breaks(&[macintosh(5, "1.0")]), ["name/version-string"]);
}

#[test]
fn a_postscript_name_with_a_space_fails() {
    assert_eq!(breaks(&[windows(6, "My Font")]), ["name/postscript-name"]);
}

#[test]
fn a_postscript_name_with_an_excluded_character_fails() {
    for character in "[](){}<>/%".chars() {
        assert_eq!(
            breaks(&[windows(6, &format!("Font{character}"))]),
            ["name/postscript-name"],
            "{character}"
        );
    }
}

#[test]
fn a_postscript_name_outside_ascii_fails() {
    assert_eq!(breaks(&[windows(6, "Fönt")]), ["name/postscript-name"]);
    assert_eq!(
        breaks(&[(1, 0, 0, 6, vec![b'F', 0x80])]),
        ["name/postscript-name"]
    );
}

#[test]
fn a_postscript_name_of_64_characters_fails() {
    assert_eq!(
        breaks(&[windows(6, &"a".repeat(64))]),
        ["name/postscript-name"]
    );
}

#[test]
fn a_postscript_name_of_63_characters_passes() {
    assert_eq!(breaks(&[windows(6, &"a".repeat(63))]), NONE);
    assert_eq!(breaks(&[macintosh(6, "Font-Regular")]), NONE);
}

#[test]
fn a_cid_findfont_name_with_a_slash_fails() {
    assert_eq!(breaks(&[windows(20, "Font/H")]), ["name/cid-findfont-name"]);
}

#[test]
fn a_long_cid_findfont_name_passes() {
    assert_eq!(breaks(&[windows(20, &"a".repeat(64))]), NONE);
}

#[test]
fn variations_prefixes_that_differ_fail() {
    assert_eq!(
        breaks(&[macintosh(25, "FontA"), windows(25, "FontB")]),
        ["name/variations-prefix-identical"]
    );
}

#[test]
fn variations_prefixes_that_agree_pass() {
    assert_eq!(breaks(&[macintosh(25, "Font"), windows(25, "Font")]), NONE);
}

/// What a font breaks with `extra` names and bit 8 of `fsSelection` set.
fn wws_breaks(extra: &[Name]) -> Vec<&'static str> {
    let mut records = good_names();
    records.extend_from_slice(extra);
    let mut tables = truetype();
    *table(&mut tables, b"name") = name(0, &records, None);
    let os2 = table(&mut tables, b"OS/2");
    set_os2_version(os2, 4);
    put_u16(os2, 62, 0x140);
    failures(&truetype_font(tables))
}

#[test]
fn a_wws_family_name_with_the_wws_bit_fails() {
    assert_eq!(
        wws_breaks(&[windows(21, "Font Display")]),
        ["name/wws-names-with-bit-8"]
    );
    assert_eq!(
        wws_breaks(&[windows(22, "Bold")]),
        ["name/wws-names-with-bit-8"]
    );
}

#[test]
fn the_wws_bit_without_wws_names_passes() {
    assert_eq!(wws_breaks(&[]), NONE);
    assert_eq!(breaks(&[windows(21, "Font Display")]), NONE);
}

#[test]
fn a_windows_name_encoding_the_cmap_lacks_fails() {
    assert_eq!(
        breaks(&[(3, 10, 0x409, 1, utf16("A"))]),
        ["name/windows-encoding-matches-cmap"]
    );
}

#[test]
fn a_windows_name_encoding_without_windows_cmap_subtables_is_not_applicable() {
    let mut tables = truetype();
    *table(&mut tables, b"cmap") = cmap(&[(0, 3, format4(0))]);
    assert!(matches!(
        outcome(&truetype_font(tables), "name/windows-encoding-matches-cmap"),
        Outcome::NotApplicable(_)
    ));
}

/// What a font breaks whose only Windows subtable and name are of `encoding`.
fn windows_encoding_breaks(encoding: u16, string: Vec<u8>) -> Vec<&'static str> {
    let mut tables = truetype();
    *table(&mut tables, b"cmap") = cmap(&[(0, 3, format4(0)), (3, encoding, format4(0))]);
    let records = [(0, 3, 0, 1, utf16("A")), (3, encoding, 0x409, 1, string)];
    *table(&mut tables, b"name") = name(0, &records, None);
    failures(&truetype_font(tables))
}

#[test]
fn a_windows_name_of_odd_length_fails() {
    assert_eq!(
        windows_encoding_breaks(0, vec![0, 0x41, 0]),
        ["name/windows-utf16"]
    );
}

#[test]
fn a_windows_name_with_a_lone_surrogate_fails() {
    assert_eq!(
        breaks(&[(3, 1, 0x409, 4, words(&[0xDC00]))]),
        ["name/windows-utf16"]
    );
}

#[test]
fn a_windows_name_in_a_code_page_is_not_read_as_utf16() {
    for encoding in [3, 4, 5] {
        assert_eq!(
            windows_encoding_breaks(encoding, vec![0xA4, 0xA4, 0x41]),
            NONE,
            "encoding {encoding}"
        );
    }
}

#[test]
fn a_reserved_name_id_fails() {
    for id in [26, 255] {
        assert_eq!(
            breaks(&[windows(id, "A")]),
            ["name/reserved-name-ids"],
            "name ID {id}"
        );
    }
}

#[test]
fn name_ids_next_to_the_reserved_range_pass() {
    assert_eq!(breaks(&[windows(25, "A"), windows(256, "A")]), NONE);
}

#[test]
fn a_version_string_without_a_version_number_fails() {
    for text in ["Version 1", "Version 1.x", "Version one"] {
        assert_eq!(
            breaks(&[windows(5, text)]),
            ["name/version-number", "name/version-string"],
            "{text}"
        );
    }
}

#[test]
fn name_id_15_fails() {
    assert_eq!(breaks(&[windows(15, "A")]), ["name/name-id-15-reserved"]);
}

#[test]
fn a_reserved_windows_name_encoding_fails() {
    for encoding in [7, 8, 9] {
        assert_eq!(
            windows_encoding_breaks(encoding, utf16("A")),
            [
                "name/windows-encoding-reserved",
                "cmap/windows-encoding-reserved"
            ],
            "encoding {encoding}"
        );
    }
}

/// What a font breaks whose Font Subfamily name is `subfamily`, with the
/// style bits `fs_selection` in `OS/2` and the same style in `head`.
fn style_breaks(subfamily: &str, fs_selection: u16) -> Vec<&'static str> {
    let mut records = good_names();
    records.retain(|record| record.3 != 2);
    records.push(windows(2, subfamily));
    records.sort_by_key(|record| (record.0, record.1, record.2, record.3));
    let mut tables = truetype();
    *table(&mut tables, b"name") = name(0, &records, None);
    put_u16(table(&mut tables, b"OS/2"), 62, fs_selection);
    let mac_style = fs_selection >> 5 & 1 | (fs_selection & 1) << 1;
    put_u16(table(&mut tables, b"head"), 44, mac_style);
    failures(&truetype_font(tables))
}

#[test]
fn a_subfamily_of_the_four_styles_that_fs_selection_does_not_reflect_fails() {
    for (subfamily, bits) in [
        ("Regular", 0x40),
        ("Italic", 0x01),
        ("Bold", 0x20),
        ("Bold Italic", 0x21),
    ] {
        assert_eq!(style_breaks(subfamily, bits), NONE, "{subfamily}");
        for other in [0x40, 0x01, 0x20, 0x21] {
            if other != bits {
                assert_eq!(
                    style_breaks(subfamily, other),
                    ["name/subfamily-matches-fs-selection"],
                    "{subfamily} with 0x{other:02X}"
                );
            }
        }
    }
}

#[test]
fn a_subfamily_outside_the_four_styles_is_not_checked() {
    assert_eq!(style_breaks("Condensed", 0x20), NONE);
}
