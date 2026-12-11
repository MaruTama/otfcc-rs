//! Rules of the `OS/2` chapter, and the `post` versions: each fails on a
//! font broken in the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use otfcc_conform::Outcome;
use support::*;

const NONE: [&str; 0] = [];

/// What a font breaks whose `OS/2` table is of `version` and then changed.
fn breaks(version: u16, change: impl FnOnce(&mut Vec<u8>)) -> Vec<&'static str> {
    truetype_breaks(b"OS/2", |os2| {
        set_os2_version(os2, version);
        change(os2);
    })
}

#[test]
fn every_version_of_the_table_passes() {
    for version in 0..=5 {
        assert_eq!(breaks(version, |_| {}), NONE, "version {version}");
    }
}

#[test]
fn a_version_past_5_fails() {
    assert_eq!(
        truetype_breaks(b"OS/2", |os2| put_u16(os2, 0, 9)),
        ["os2/version"]
    );
}

#[test]
fn a_table_shorter_than_its_version_fails() {
    assert_eq!(breaks(4, |os2| os2.truncate(86)), ["os2/length"]);
    assert_eq!(breaks(5, |os2| os2.truncate(96)), ["os2/length"]);
}

#[test]
fn a_version_0_table_that_stops_after_us_last_char_index_passes() {
    assert_eq!(breaks(0, |os2| os2.truncate(68)), NONE);
}

#[test]
fn a_weight_class_out_of_range_fails() {
    assert_eq!(breaks(4, |os2| put_u16(os2, 4, 0)), ["os2/weight-class"]);
    assert_eq!(breaks(4, |os2| put_u16(os2, 4, 1001)), ["os2/weight-class"]);
}

#[test]
fn a_width_class_out_of_range_fails() {
    assert_eq!(breaks(4, |os2| put_u16(os2, 6, 0)), ["os2/width-class"]);
    assert_eq!(breaks(4, |os2| put_u16(os2, 6, 10)), ["os2/width-class"]);
}

#[test]
fn a_reserved_fs_type_bit_fails() {
    for bits in [0x0001, 0x0010, 0x0400] {
        assert_eq!(
            breaks(4, |os2| put_u16(os2, 8, bits)),
            ["os2/fs-type-reserved"]
        );
    }
}

#[test]
fn the_assigned_fs_type_bits_pass() {
    assert_eq!(breaks(4, |os2| put_u16(os2, 8, 0x0308)), NONE);
}

#[test]
fn two_embedding_permissions_fail_from_version_3() {
    assert_eq!(
        breaks(3, |os2| put_u16(os2, 8, 0x000C)),
        ["os2/fs-type-exclusive"]
    );
    assert_eq!(breaks(2, |os2| put_u16(os2, 8, 0x000C)), NONE);
}

#[test]
fn a_size_that_is_not_positive_fails() {
    assert_eq!(breaks(4, |os2| put_u16(os2, 12, 0)), ["os2/sizes-positive"]);
    assert_eq!(
        breaks(4, |os2| put_u16(os2, 12, 0xFFFF)),
        ["os2/sizes-positive"]
    );
}

#[test]
fn a_reserved_unicode_range_bit_fails() {
    assert_eq!(
        breaks(4, |os2| put_u32(os2, 54, 1 << 27)),
        ["os2/unicode-range-reserved"]
    );
    assert_eq!(breaks(4, |os2| put_u32(os2, 54, 1 << 26)), NONE);
}

#[test]
fn a_reserved_fs_selection_bit_fails() {
    assert_eq!(
        breaks(3, |os2| put_u16(os2, 62, 0x00C0)),
        ["os2/fs-selection-reserved"]
    );
    assert_eq!(breaks(4, |os2| put_u16(os2, 62, 0x00C0)), NONE);
    assert_eq!(
        breaks(4, |os2| put_u16(os2, 62, 0x0440)),
        ["os2/fs-selection-reserved"]
    );
}

#[test]
fn regular_with_bold_fails() {
    let mut tables = truetype();
    put_u16(table(&mut tables, b"OS/2"), 62, 0x60);
    put_u16(table(&mut tables, b"head"), 44, 1);
    assert_eq!(
        failures(&truetype_font(tables)),
        ["os2/fs-selection-regular"]
    );
}

#[test]
fn optical_sizes_out_of_order_fail() {
    let reversed = |os2: &mut Vec<u8>| {
        put_u16(os2, 96, 400);
        put_u16(os2, 98, 400);
    };
    assert_eq!(breaks(5, reversed), ["os2/optical-size-order"]);
}

#[test]
fn optical_sizes_past_their_limits_fail() {
    assert_eq!(
        breaks(5, |os2| put_u16(os2, 98, 1)),
        ["os2/optical-size-limits"]
    );
}

#[test]
fn a_version_4_table_has_no_optical_sizes() {
    let font = truetype_font({
        let mut tables = truetype();
        set_os2_version(table(&mut tables, b"OS/2"), 4);
        tables
    });
    assert!(matches!(
        outcome(&font, "os2/optical-size-order"),
        Outcome::NotApplicable(_)
    ));
}

fn variable(change: impl FnOnce(&mut Tables)) -> Vec<&'static str> {
    let mut tables = truetype();
    tables.extend([(*b"fvar", vec![0; 16]), (*b"STAT", vec![0; 20])]);
    put_u16(table(&mut tables, b"head"), 16, 2);
    let os2 = table(&mut tables, b"OS/2");
    set_os2_version(os2, 4);
    put_u16(os2, 62, 0x00C0);
    put_u16(os2, 68, 800);
    put_u16(table(&mut tables, b"hhea"), 4, 800);
    change(&mut tables);
    failures(&truetype_font(tables))
}

#[test]
fn a_variable_font_that_keeps_the_recommendations_passes() {
    assert_eq!(variable(|_| {}), NONE);
}

#[test]
fn a_variable_font_without_use_typo_metrics_fails() {
    assert_eq!(
        variable(|tables| put_u16(table(tables, b"OS/2"), 62, 0x0040)),
        ["os2/variable-use-typo-metrics"]
    );
}

#[test]
fn a_variable_font_whose_hhea_differs_from_the_typo_metrics_fails() {
    assert_eq!(
        variable(|tables| put_u16(table(tables, b"hhea"), 4, 900)),
        ["os2/variable-hhea-matches-typo"]
    );
}

#[test]
fn a_static_font_may_differ_from_the_typo_metrics() {
    assert_eq!(truetype_breaks(b"hhea", |hhea| put_u16(hhea, 4, 900)), NONE);
}

#[test]
fn a_post_version_the_specification_does_not_define_fails() {
    assert_eq!(
        truetype_breaks(b"post", |post| put_u32(post, 0, 0x0004_0000)),
        ["post/version"]
    );
}

#[test]
fn post_version_2_5_fails_as_deprecated() {
    assert_eq!(
        truetype_breaks(b"post", |post| {
            put_u32(post, 0, 0x0002_5000);
            post.extend([0, 2, 0, 0]);
        }),
        ["post/version-deprecated"]
    );
}

#[test]
fn a_strikeout_size_that_is_not_the_underline_thickness_fails() {
    assert_eq!(
        truetype_breaks(b"post", |post| put_u16(post, 10, 49)),
        ["os2/strikeout-matches-underline"]
    );
}

/// A format 12 subtable of one supplementary character.
fn supplementary() -> Vec<u8> {
    grouped(12, &[(0x1F600, 0x1F600, 1)])
}

/// What a font breaks with the subtables `records` and an `OS/2` table of
/// `version`, changed.
fn cmap_breaks(
    records: &[(u16, u16, Vec<u8>)],
    version: u16,
    change: impl FnOnce(&mut Vec<u8>),
) -> Vec<&'static str> {
    let mut tables = truetype();
    *table(&mut tables, b"cmap") = cmap(records);
    let os2 = table(&mut tables, b"OS/2");
    set_os2_version(os2, version);
    change(os2);
    failures(&truetype_font(tables))
}

#[test]
fn a_last_character_index_below_0xffff_with_supplementary_characters_fails() {
    let records = [
        (3, 1, format4(0)),
        (
            3,
            10,
            grouped(12, &[(0x41, 0x41, 1), (0x1F600, 0x1F600, 1)]),
        ),
    ];
    assert_eq!(
        cmap_breaks(&records, 0, |os2| put_u16(os2, 66, 0x41)),
        ["os2/last-char-index-supplementary"]
    );
    assert_eq!(
        cmap_breaks(&[(3, 1, format4(0))], 0, |os2| put_u16(os2, 66, 0x41)),
        NONE
    );
}

#[test]
fn a_first_character_index_below_0xffff_with_only_supplementary_characters_fails() {
    let records = [(0, 4, supplementary())];
    assert_eq!(
        cmap_breaks(&records, 0, |os2| put_u16(os2, 64, 0x20)),
        ["os2/first-char-index-supplementary"]
    );
    assert_eq!(
        cmap_breaks(&records, 0, |os2| put_u16(os2, 64, 0xFFFF)),
        NONE
    );
}

/// What a symbol font breaks: its Windows subtable and name are of
/// encoding 0.
fn symbol_breaks(change: impl FnOnce(&mut Vec<u8>)) -> Vec<&'static str> {
    let mut tables = truetype();
    *table(&mut tables, b"cmap") = cmap(&[(3, 0, format4(0))]);
    *table(&mut tables, b"name") = name(0, &[(3, 0, 0x409, 1, utf16("A"))], None);
    let os2 = table(&mut tables, b"OS/2");
    set_os2_version(os2, 1);
    change(os2);
    failures(&truetype_font(tables))
}

#[test]
fn a_symbol_font_without_the_symbol_code_page_bit_fails() {
    assert_eq!(symbol_breaks(|_| {}), ["os2/symbol-code-page-bit"]);
    assert_eq!(symbol_breaks(|os2| put_u32(os2, 78, 1 << 31)), NONE);
}

#[test]
fn a_height_of_a_letter_the_font_lacks_fails() {
    for at in [86, 88] {
        assert_eq!(
            breaks(2, |os2| put_u16(os2, at, 500)),
            ["os2/heights-without-letters"],
            "the field at {at}"
        );
    }
}

#[test]
fn a_height_of_a_letter_the_font_has_passes() {
    for (at, letter) in [(86, 0x78), (88, 0x48)] {
        let records = [(0, 3, format4_of(0, letter)), (3, 1, format4_of(0, letter))];
        assert_eq!(
            cmap_breaks(&records, 2, |os2| put_u16(os2, at, 500)),
            NONE,
            "the field at {at}"
        );
    }
}
