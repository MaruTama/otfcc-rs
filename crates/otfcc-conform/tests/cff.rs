//! Rules about the inside of the `CFF ` table: each fails on a font broken
//! in the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use otfcc_conform::Outcome;
use support::*;

fn breaks(cff: Vec<u8>) -> Vec<&'static str> {
    cff_breaks(b"CFF ", |table| *table = cff)
}

/// Where the INDEX after the one at `at` starts. Offsets are one byte.
fn after(cff: &[u8], at: usize) -> usize {
    match usize::from(u16_at(cff, at)) {
        0 => at + 2,
        count => at + 3 + count + usize::from(cff[at + 3 + count]),
    }
}

const NAMES: usize = 4;

#[test]
fn two_names_in_the_name_index_fail() {
    assert_eq!(
        breaks(cff(&[b"Font", b"Other"], &[], 2)),
        ["cff/name-index-one-font"]
    );
}

#[test]
fn a_header_offsize_of_zero_fails() {
    let mut table = good_cff();
    table[3] = 0;
    assert_eq!(breaks(table), ["cff/offsize-range"]);
}

#[test]
fn an_index_offsize_of_five_fails() {
    let mut table = good_cff();
    let strings = after(&table, after(&table, NAMES));
    table[strings + 2] = 5;
    assert_eq!(breaks(table), ["cff/offsize-range"]);
}

#[test]
fn a_first_offset_that_is_not_one_fails() {
    let mut table = good_cff();
    table[NAMES + 3] = 2;
    assert_eq!(breaks(table), ["cff/index-first-offset"]);
}

#[test]
fn offsets_that_decrease_fail() {
    let mut table = good_cff();
    let strings = after(&table, after(&table, NAMES));
    table[strings + 4] = 9;
    assert_eq!(breaks(table), ["cff/index-offsets-ascending"]);
}

#[test]
fn a_cff_table_that_ends_inside_an_index_is_undecided() {
    let mut tables = opentype_cff();
    table(&mut tables, b"CFF ").truncate(8);
    let font = cff_font(tables);
    for id in ["cff/index-first-offset", "cff/index-offsets-ascending"] {
        assert!(matches!(outcome(&font, id), Outcome::Undecided(_)), "{id}");
    }
}

#[test]
fn a_font_without_cff_has_no_index_to_check() {
    let font = truetype_font(truetype());
    for id in [
        "cff/name-index-one-font",
        "cff/offsize-range",
        "cff/index-first-offset",
        "cff/charstring-type",
        "cff/num-glyphs-matches-charstrings",
    ] {
        assert!(
            matches!(outcome(&font, id), Outcome::NotApplicable(_)),
            "{id}"
        );
    }
}

#[test]
fn a_charstring_type_of_1_fails() {
    assert_eq!(
        breaks(cff(&[b"Font"], &[140, 12, 6], 2)),
        ["cff/charstring-type"]
    );
}

#[test]
fn a_charstring_type_of_2_written_out_passes() {
    assert!(breaks(cff(&[b"Font"], &[141, 12, 6], 2)).is_empty());
}

#[test]
fn a_charstrings_index_that_differs_from_maxp_fails() {
    assert_eq!(
        breaks(cff(&[b"Font"], &[], 3)),
        ["cff/num-glyphs-matches-charstrings"]
    );
}

#[test]
fn a_top_dict_with_a_reserved_byte_is_undecided() {
    let font = cff_font({
        let mut tables = opentype_cff();
        *table(&mut tables, b"CFF ") = cff(&[b"Font"], &[255], 2);
        tables
    });
    assert!(matches!(
        outcome(&font, "cff/charstring-type"),
        Outcome::Undecided(_)
    ));
}

const NONE: [&str; 0] = [];

fn parts_break(parts: CffParts) -> Vec<&'static str> {
    breaks(parts.build())
}

fn cid(change: impl FnOnce(&mut CidParts)) -> CffParts {
    let mut parts = CffParts::cid();
    change(parts.cid.as_mut().unwrap());
    parts
}

/// What a font of three glyphs breaks whose charset is `charset`.
fn charset_outcome(charset: &[u8]) -> Outcome {
    let mut tables = opentype_cff();
    *table(&mut tables, b"CFF ") = CffParts {
        glyphs: 3,
        charset: Some(charset.to_vec()),
        ..CffParts::plain()
    }
    .build();
    put_u16(table(&mut tables, b"maxp"), 4, 3);
    *table(&mut tables, b"hmtx") = vec![0; 10];
    let font = cff_font(tables);
    assert_eq!(
        failures(&font)
            .into_iter()
            .filter(|id| *id != "cff/charset-unique")
            .collect::<Vec<_>>(),
        NONE
    );
    outcome(&font, "cff/charset-unique")
}

#[test]
fn a_cid_keyed_font_passes() {
    assert_eq!(parts_break(CffParts::cid()), NONE);
}

#[test]
fn a_font_name_with_a_space_fails() {
    assert_eq!(
        breaks(cff(&[b"My Font"], &[], 2)),
        ["cff/font-name-characters"]
    );
}

#[test]
fn a_font_name_of_128_characters_fails() {
    assert_eq!(
        breaks(cff(&[&[b'a'; 128]], &[], 2)),
        ["cff/font-name-characters"]
    );
    assert_eq!(breaks(cff(&[&[b'a'; 127]], &[], 2)), NONE);
}

#[test]
fn a_reserved_byte_in_a_dict_fails() {
    assert_eq!(
        breaks(cff(&[b"Font"], &[255], 2)),
        ["cff/dict-reserved-bytes"]
    );
    assert_eq!(
        parts_break(CffParts {
            private: Some(vec![22]),
            ..CffParts::plain()
        }),
        ["cff/dict-reserved-bytes"]
    );
}

#[test]
fn a_reserved_operator_in_a_dict_fails() {
    assert_eq!(
        breaks(cff(&[b"Font"], &[139, 12, 15], 2)),
        ["cff/dict-reserved-operators"]
    );
    assert_eq!(
        parts_break(cid(|cid| cid.privates = vec![Some(vec![139, 12, 24])])),
        ["cff/dict-reserved-operators"]
    );
}

#[test]
fn a_cid_top_dict_that_begins_with_another_operator_fails() {
    assert_eq!(
        parts_break(cid(|cid| cid.before_ros = vec![139, 0])),
        ["cff/cid-top-dict-begins-with-ros"]
    );
}

#[test]
fn a_synthetic_base_operator_that_is_not_first_fails() {
    assert_eq!(
        breaks(cff(&[b"Font"], &[139, 0, 139, 12, 20], 2)),
        ["cff/synthetic-base-first"]
    );
    assert_eq!(breaks(cff(&[b"Font"], &[139, 12, 20], 2)), NONE);
}

#[test]
fn a_font_without_charstrings_fails() {
    assert_eq!(
        breaks(cff(&[b"Font"], &[], 0)),
        [
            "cff/num-glyphs-matches-charstrings",
            "cff/charstrings-notdef"
        ]
    );
}

#[test]
fn a_charset_that_names_two_glyphs_alike_fails() {
    for charset in [
        &[0, 1, 0x87, 1, 0x87][..],
        &[0, 0, 0, 0, 5],
        &[1, 0, 5, 0, 0, 5, 0],
        &[2, 0, 5, 0, 0, 0, 5, 0, 0],
    ] {
        assert!(
            matches!(charset_outcome(charset), Outcome::Fail(_)),
            "{charset:?}"
        );
    }
}

#[test]
fn a_charset_of_each_format_passes() {
    for charset in [&[0, 0, 5, 0, 6][..], &[1, 0, 5, 1], &[2, 0, 5, 0, 1]] {
        assert_eq!(charset_outcome(charset), Outcome::Pass, "{charset:?}");
    }
}

#[test]
fn a_charset_that_ends_early_is_undecided() {
    assert!(matches!(charset_outcome(&[0, 0, 5]), Outcome::Undecided(_)));
}

#[test]
fn a_cid_keyed_font_with_a_predefined_charset_fails() {
    assert_eq!(
        parts_break(CffParts {
            charset: None,
            ..CffParts::cid()
        }),
        ["cff/cid-charset-not-predefined"]
    );
}

#[test]
fn a_font_without_a_private_dict_fails() {
    assert_eq!(
        parts_break(CffParts {
            private: None,
            ..CffParts::plain()
        }),
        ["cff/private-dict-required"]
    );
    assert_eq!(
        parts_break(cid(|cid| cid.privates = vec![Some(Vec::new()), None])),
        ["cff/private-dict-required"]
    );
}

fn private_breaks(private: &[u8]) -> Vec<&'static str> {
    parts_break(CffParts {
        private: Some(private.to_vec()),
        ..CffParts::plain()
    })
}

#[test]
fn other_blues_before_blue_values_fail() {
    assert_eq!(
        private_breaks(&[139, 139, 7, 139, 139, 6]),
        ["cff/blues-order"]
    );
    assert_eq!(private_breaks(&[139, 139, 7]), ["cff/blues-order"]);
    assert_eq!(private_breaks(&[139, 139, 6, 139, 139, 7]), NONE);
}

#[test]
fn family_other_blues_before_family_blues_fail() {
    assert_eq!(
        private_breaks(&[139, 139, 9, 139, 139, 8]),
        ["cff/blues-order"]
    );
    assert_eq!(
        parts_break(cid(|cid| cid.privates = vec![Some(vec![139, 139, 9])])),
        ["cff/blues-order"]
    );
    assert_eq!(private_breaks(&[139, 139, 8, 139, 139, 9]), NONE);
}

fn fd_select_breaks(fd_select: &[u8]) -> Vec<&'static str> {
    parts_break(cid(|cid| cid.fd_select = fd_select.to_vec()))
}

#[test]
fn an_fd_select_whose_first_range_starts_past_glyph_0_fails() {
    assert_eq!(
        fd_select_breaks(&[3, 0, 1, 0, 1, 0, 0, 2]),
        ["cff/fdselect-first-range"]
    );
}

#[test]
fn fd_select_ranges_that_do_not_increase_fail() {
    assert_eq!(
        fd_select_breaks(&[3, 0, 2, 0, 0, 0, 0, 0, 0, 0, 2]),
        ["cff/fdselect-ranges-increasing"]
    );
    assert_eq!(fd_select_breaks(&[3, 0, 2, 0, 0, 0, 0, 1, 0, 0, 2]), NONE);
}

#[test]
fn an_fd_select_sentinel_that_is_not_the_glyph_count_fails() {
    assert_eq!(
        fd_select_breaks(&[3, 0, 1, 0, 0, 0, 0, 9]),
        ["cff/fdselect-sentinel"]
    );
}

#[test]
fn an_fd_select_of_format_0_passes() {
    assert_eq!(fd_select_breaks(&[0, 0, 0]), NONE);
}

#[test]
fn a_real_number_with_the_reserved_nibble_fails() {
    assert_eq!(
        breaks(cff(&[b"Font"], &[30, 0x1D, 0xFF, 12, 2], 2)),
        ["cff/real-number-reserved-nibble"]
    );
    assert_eq!(breaks(cff(&[b"Font"], &[30, 0x1A, 0x5F, 12, 2], 2)), NONE);
}

#[test]
fn a_cid_keyed_font_with_an_encoding_fails() {
    assert_eq!(
        parts_break(CffParts {
            top: vec![139, 16],
            ..CffParts::cid()
        }),
        ["cff/cid-no-encoding"]
    );
}
