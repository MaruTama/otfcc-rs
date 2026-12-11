//! Rules about the tables every font has, and `loca`: each fails on a font
//! broken in the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use otfcc_conform::Outcome;
use support::*;

fn head_breaks(change: impl FnOnce(&mut Vec<u8>)) -> Vec<&'static str> {
    truetype_breaks(b"head", change)
}

#[test]
fn a_head_version_other_than_1_0_fails() {
    assert_eq!(head_breaks(|head| put_u16(head, 2, 1)), ["head/version"]);
}

#[test]
fn a_wrong_magic_number_fails() {
    assert_eq!(
        head_breaks(|head| put_u32(head, 12, 0x5F0F_3CF4)),
        ["head/magic-number"]
    );
}

#[test]
fn the_reserved_flag_fails() {
    assert_eq!(
        head_breaks(|head| put_u16(head, 16, 0x8000)),
        ["head/flags-reserved"]
    );
}

#[test]
fn a_flag_opentype_does_not_use_fails() {
    assert_eq!(
        head_breaks(|head| put_u16(head, 16, 1 << 5)),
        ["head/flags-unused"]
    );
    assert_eq!(
        head_breaks(|head| put_u16(head, 16, 1 << 8)),
        ["head/flags-unused"]
    );
}

#[test]
fn units_per_em_out_of_range_fails() {
    assert_eq!(
        head_breaks(|head| put_u16(head, 18, 15)),
        ["head/units-per-em"]
    );
    assert_eq!(
        head_breaks(|head| put_u16(head, 18, 16385)),
        ["head/units-per-em"]
    );
}

#[test]
fn a_reserved_mac_style_bit_fails() {
    assert_eq!(
        head_breaks(|head| put_u16(head, 44, 1 << 7)),
        ["head/mac-style-reserved"]
    );
}

#[test]
fn mac_style_that_disagrees_with_fs_selection_fails() {
    assert_eq!(
        head_breaks(|head| put_u16(head, 44, 1)),
        ["head/mac-style-agrees"]
    );
    assert_eq!(
        head_breaks(|head| put_u16(head, 44, 2)),
        ["head/mac-style-agrees"]
    );
    assert_eq!(
        truetype_breaks(b"OS/2", |os2| put_u16(os2, 62, 0x20)),
        ["head/mac-style-agrees"]
    );
}

#[test]
fn bold_in_both_tables_passes() {
    let mut tables = truetype();
    put_u16(table(&mut tables, b"head"), 44, 1);
    put_u16(table(&mut tables, b"OS/2"), 62, 0x20);
    assert!(failures(&truetype_font(tables)).is_empty());
}

#[test]
fn an_unknown_index_to_loc_format_fails() {
    assert_eq!(
        head_breaks(|head| put_u16(head, 50, 2)),
        ["head/index-to-loc-format"]
    );
}

#[test]
fn a_glyph_data_format_other_than_0_fails() {
    assert_eq!(
        head_breaks(|head| put_u16(head, 52, 1)),
        ["head/glyph-data-format"]
    );
}

#[test]
fn a_head_table_that_is_too_short_is_undecided() {
    let mut tables = truetype();
    table(&mut tables, b"head").truncate(20);
    assert!(matches!(
        outcome(&truetype_font(tables), "head/units-per-em"),
        Outcome::Undecided(_)
    ));
}

fn hhea_breaks(change: impl FnOnce(&mut Vec<u8>)) -> Vec<&'static str> {
    truetype_breaks(b"hhea", change)
}

#[test]
fn an_hhea_version_other_than_1_0_fails() {
    assert_eq!(hhea_breaks(|hhea| put_u16(hhea, 0, 2)), ["hhea/version"]);
}

#[test]
fn a_reserved_hhea_field_that_is_not_zero_fails() {
    assert_eq!(
        hhea_breaks(|hhea| put_u16(hhea, 28, 1)),
        ["hhea/reserved-zero"]
    );
}

#[test]
fn a_metric_data_format_other_than_0_fails() {
    assert_eq!(
        hhea_breaks(|hhea| put_u16(hhea, 32, 1)),
        ["hhea/metric-data-format"]
    );
}

#[test]
fn more_metrics_than_glyphs_fail() {
    assert_eq!(hhea_breaks(|hhea| put_u16(hhea, 34, 3)), ["hmtx/length"]);
}

#[test]
fn an_hmtx_table_too_short_for_its_glyphs_fails() {
    assert_eq!(
        truetype_breaks(b"hmtx", |hmtx| hmtx.truncate(6)),
        ["hmtx/length"]
    );
}

#[test]
fn side_bearings_after_the_metrics_count_toward_the_length() {
    let mut tables = truetype();
    put_u16(table(&mut tables, b"hhea"), 34, 1);
    table(&mut tables, b"hmtx").truncate(6);
    assert!(failures(&truetype_font(tables)).is_empty());
}

#[test]
fn a_truetype_font_with_maxp_0_5_fails() {
    assert_eq!(
        truetype_breaks(b"maxp", |maxp| *maxp = vec![0, 0, 0x50, 0, 0, 2]),
        ["maxp/version-matches-outlines"]
    );
}

#[test]
fn a_cff_font_with_maxp_1_0_fails() {
    assert_eq!(
        cff_breaks(b"maxp", |maxp| {
            *maxp = vec![0; 32];
            put_u32(maxp, 0, 0x0001_0000);
            put_u16(maxp, 4, 2);
        }),
        ["maxp/version-matches-outlines"]
    );
}

#[test]
fn loca_offsets_that_decrease_fail() {
    assert_eq!(
        truetype_breaks(b"loca", |loca| *loca = words(&[2, 0, 2])),
        ["loca/offsets-ascending"]
    );
}

#[test]
fn a_loca_table_too_short_for_its_glyphs_fails() {
    assert_eq!(
        truetype_breaks(b"loca", |loca| loca.truncate(4)),
        ["loca/length"]
    );
}

#[test]
fn a_loca_offset_past_the_end_of_glyf_fails() {
    assert_eq!(
        truetype_breaks(b"loca", |loca| *loca = words(&[0, 6, 7])),
        ["loca/offsets-in-glyf"]
    );
}

#[test]
fn long_loca_offsets_are_read_as_they_are() {
    let mut tables = truetype();
    put_u16(table(&mut tables, b"head"), 50, 1);
    *table(&mut tables, b"loca") = [0u32, 12, 12]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    assert!(failures(&truetype_font(tables)).is_empty());
}

#[test]
fn a_cff_font_with_post_2_0_fails() {
    assert_eq!(
        cff_breaks(b"post", |post| *post = post2(2, &[b"a", b"b"])),
        ["post/version-with-cff"]
    );
}

#[test]
fn a_post_2_0_table_that_keeps_its_rules_passes() {
    let font = truetype_font({
        let mut tables = truetype();
        *table(&mut tables, b"post") = post2(2, &[b"a", b"b"]);
        tables
    });
    assert!(failures(&font).is_empty());
    assert_eq!(outcome(&font, "post/glyph-name-length"), Outcome::Pass);
}

#[test]
fn a_post_glyph_count_that_differs_from_maxp_fails() {
    assert_eq!(
        truetype_breaks(b"post", |post| *post = post2(3, &[b"a", b"b"])),
        ["post/num-glyphs-matches-maxp"]
    );
}

#[test]
fn a_glyph_name_of_64_characters_fails() {
    assert_eq!(
        truetype_breaks(b"post", |post| *post = post2(2, &[&[b'a'; 64], b"b"])),
        ["post/glyph-name-length"]
    );
}

#[test]
fn a_glyph_name_of_63_characters_passes() {
    assert!(truetype_breaks(b"post", |post| *post = post2(2, &[&[b'a'; 63], b"b"])).is_empty());
}

fn name_breaks(version: u16, records: &[Name], tags: Option<u16>) -> Vec<&'static str> {
    truetype_breaks(b"name", |table| *table = name(version, records, tags))
}

#[test]
fn name_records_out_of_order_fail() {
    let mut records = good_names();
    records.swap(0, 1);
    assert_eq!(name_breaks(0, &records, None), ["name/records-sorted"]);
}

#[test]
fn name_records_out_of_name_id_order_fail() {
    let records = [(0, 3, 0, 2, words(&[0x41])), (0, 3, 0, 1, words(&[0x41]))];
    assert_eq!(name_breaks(0, &records, None), ["name/records-sorted"]);
}

#[test]
fn a_language_tag_id_in_a_version_0_table_fails() {
    let records = [(0, 3, 0x8000, 1, words(&[0x41]))];
    assert_eq!(
        name_breaks(0, &records, None),
        ["name/version-0-language-ids"]
    );
}

#[test]
fn a_language_id_past_the_language_tags_fails() {
    let records = [(0, 3, 0x8001, 1, words(&[0x41]))];
    assert_eq!(
        name_breaks(1, &records, Some(1)),
        ["name/language-tag-range"]
    );
}

#[test]
fn a_language_id_with_a_language_tag_passes() {
    let records = [(0, 3, 0x8000, 1, words(&[0x41]))];
    assert!(name_breaks(1, &records, Some(1)).is_empty());
}

#[test]
fn a_name_string_past_the_end_of_the_table_fails() {
    assert_eq!(
        truetype_breaks(b"name", |name| put_u16(name, 6 + 8, 200)),
        ["name/strings-in-table"]
    );
}

#[test]
fn a_unicode_name_of_odd_length_fails() {
    let records = [(0, 3, 0, 1, vec![0, 0x41, 0])];
    assert_eq!(name_breaks(0, &records, None), ["name/unicode-utf16"]);
}

#[test]
fn a_unicode_name_with_a_lone_surrogate_fails() {
    let records = [(0, 3, 0, 1, words(&[0xD800, 0x41]))];
    assert_eq!(name_breaks(0, &records, None), ["name/unicode-utf16"]);
}

#[test]
fn a_unicode_name_with_a_surrogate_pair_passes() {
    let records = [(0, 3, 0, 1, words(&[0xD83D, 0xDE00]))];
    assert!(name_breaks(0, &records, None).is_empty());
}

#[test]
fn a_font_direction_hint_other_than_2_fails() {
    assert_eq!(
        head_breaks(|head| put_u16(head, 48, 1)),
        ["head/font-direction-hint"]
    );
}

/// A variable font: the left side bearing point is at x = 0.
fn variable() -> Tables {
    let mut tables = truetype();
    tables.extend([(*b"fvar", vec![0; 16]), (*b"STAT", vec![0; 20])]);
    put_u16(table(&mut tables, b"head"), 16, 2);
    let os2 = table(&mut tables, b"OS/2");
    set_os2_version(os2, 4);
    put_u16(os2, 62, 0x00C0);
    tables
}

#[test]
fn a_variable_font_that_keeps_its_rules_passes() {
    assert!(failures(&truetype_font(variable())).is_empty());
}

#[test]
fn a_variable_font_without_the_left_side_bearing_flag_fails() {
    let mut tables = variable();
    put_u16(table(&mut tables, b"head"), 16, 0);
    assert_eq!(failures(&truetype_font(tables)), ["head/variable-lsb-flag"]);
}

#[test]
fn a_variable_font_without_stat_fails() {
    let mut tables = variable();
    remove(&mut tables, b"STAT");
    assert_eq!(
        failures(&truetype_font(tables)),
        ["sfnt/stat-in-variable-font"]
    );
}

#[test]
fn a_left_side_bearing_that_differs_from_x_min_fails_under_the_flag() {
    let mut tables = truetype();
    put_u16(table(&mut tables, b"head"), 16, 2);
    put_u16(table(&mut tables, b"glyf"), 2, 5);
    assert_eq!(failures(&truetype_font(tables)), ["hmtx/lsb-equals-x-min"]);
}

#[test]
fn a_left_side_bearing_may_differ_from_x_min_without_the_flag() {
    assert!(truetype_breaks(b"glyf", |glyf| put_u16(glyf, 2, 5)).is_empty());
}

#[test]
fn a_left_side_bearing_on_an_empty_glyph_fails() {
    assert_eq!(
        truetype_breaks(b"hmtx", |hmtx| put_u16(hmtx, 6, 3)),
        ["hmtx/empty-glyph-lsb-zero"]
    );
}

#[test]
fn a_side_bearing_after_the_metrics_is_read_for_its_glyph() {
    let mut tables = truetype();
    put_u16(table(&mut tables, b"hhea"), 34, 1);
    *table(&mut tables, b"hmtx") = words(&[0, 0, 3]);
    assert_eq!(
        failures(&truetype_font(tables)),
        ["hmtx/empty-glyph-lsb-zero"]
    );
}
