//! Rules about the table directory, the checksums and the encoding records:
//! each fails on a font broken in the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use otfcc_conform::{ContainerError, Document, Outcome, RULES, check};
use support::*;

const NONE: [&str; 0] = [];

fn good_font() -> Vec<u8> {
    truetype_font(truetype())
}

#[test]
fn every_rule_has_its_own_id() {
    let mut ids: Vec<_> = RULES.iter().map(|rule| rule.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), RULES.len());
}

#[test]
fn a_rule_names_the_document_it_comes_from() {
    let document = |id| {
        RULES
            .iter()
            .find(|rule| rule.id == id)
            .unwrap()
            .source
            .document
    };
    assert_eq!(document("cff/name-index-one-font"), Document::OpenType);
    assert_eq!(document("cff/index-first-offset"), Document::AdobeCff);
}

/// Asserts that every rule passes on `font` or has nothing to say of it.
fn assert_keeps_every_rule(font: &[u8]) {
    for result in check(font).unwrap() {
        assert!(
            matches!(result.outcome, Outcome::Pass | Outcome::NotApplicable(_)),
            "{}: {:?}",
            result.rule.id,
            result.outcome
        );
    }
}

#[test]
fn a_correct_truetype_font_passes_every_rule() {
    assert_keeps_every_rule(&good_font());
}

#[test]
fn a_correct_cff_font_passes_every_rule() {
    assert_keeps_every_rule(&cff_font(opentype_cff()));
}

#[test]
fn a_cff_font_with_the_truetype_version_fails() {
    assert_eq!(failures(&truetype_font(opentype_cff())), ["sfnt/version"]);
}

#[test]
fn a_truetype_font_with_the_cff_version_fails() {
    assert_eq!(failures(&cff_font(truetype())), ["sfnt/version"]);
}

#[test]
fn apples_version_tag_fails() {
    assert_eq!(failures(&build(b"true", truetype())), ["sfnt/version"]);
}

#[test]
fn a_tag_with_a_control_character_fails() {
    let mut tables = truetype();
    tables.push((*b"a\x01aa", vec![0; 4]));
    assert_eq!(failures(&truetype_font(tables)), ["sfnt/tag-bytes"]);
}

#[test]
fn a_tag_with_a_space_before_a_letter_fails() {
    let mut tables = truetype();
    tables.push((*b"a aa", vec![0; 4]));
    assert_eq!(failures(&truetype_font(tables)), ["sfnt/tag-padding"]);
}

#[test]
fn a_tag_of_four_spaces_fails() {
    let mut tables = truetype();
    tables.push((*b"    ", vec![0; 4]));
    assert_eq!(failures(&truetype_font(tables)), ["sfnt/tag-padding"]);
}

#[test]
fn a_font_without_a_required_table_fails() {
    let mut tables = truetype();
    remove(&mut tables, b"hmtx");
    assert_eq!(failures(&truetype_font(tables)), ["sfnt/required-tables"]);
}

#[test]
fn table_records_out_of_tag_order_fail() {
    let mut font = good_font();
    let (first, second) = font[12..44].split_at_mut(16);
    first.swap_with_slice(second);
    assert_eq!(failures(&font), ["sfnt/table-records-sorted"]);
}

#[test]
fn two_records_with_one_tag_fail() {
    let mut tables = truetype();
    tables.push((*b"aaaa", vec![0; 4]));
    assert_eq!(failures(&truetype_font(tables)), ["sfnt/table-tags-unique"]);
}

#[test]
fn a_table_past_the_end_of_the_file_fails() {
    let mut font = good_font();
    let at = record(&font, b"aaaa") + 12;
    put_u32(&mut font, at, 50_000);
    assert!(failures(&font).contains(&"sfnt/table-in-file"));
}

#[test]
fn a_table_off_a_four_byte_boundary_fails() {
    let mut font = good_font();
    let at = record(&font, b"post") + 8;
    let offset = u32_at(&font, at);
    font.insert(offset as usize, 0);
    put_u32(&mut font, at, offset + 1);
    fix_checksums(&mut font);
    assert_eq!(failures(&font), ["sfnt/table-alignment"]);
}

#[test]
fn padding_that_is_not_zero_fails() {
    let mut font = good_font();
    let at = table_offset(&font, b"aaaa") + 5;
    font[at] = 0xAA;
    fix_adjustment(&mut font);
    assert_eq!(failures(&font), ["sfnt/padding-zero"]);
}

#[test]
fn a_wrong_search_range_fails() {
    let mut font = good_font();
    let search_range = u16_at(&font, 6);
    put_u16(&mut font, 6, search_range * 2);
    fix_adjustment(&mut font);
    assert_eq!(failures(&font), ["sfnt/search-fields"]);
}

#[test]
fn a_wrong_table_checksum_fails() {
    let mut font = good_font();
    let at = record(&font, b"aaaa") + 4;
    let checksum = u32_at(&font, at);
    put_u32(&mut font, at, checksum.wrapping_add(1));
    fix_adjustment(&mut font);
    assert_eq!(failures(&font), ["sfnt/table-checksum"]);
}

#[test]
fn a_wrong_checksum_adjustment_fails() {
    let mut font = good_font();
    let at = table_offset(&font, b"head") + 8;
    put_u32(&mut font, at, 0x1234_5678);
    assert_eq!(failures(&font), ["head/checksum-adjustment"]);
}

#[test]
fn a_font_without_head_has_no_checksum_adjustment_to_check() {
    let mut font = good_font();
    let at = record(&font, b"head");
    font[at..at + 4].copy_from_slice(b"hfad");
    assert!(matches!(
        outcome(&font, "head/checksum-adjustment"),
        Outcome::NotApplicable(_)
    ));
}

fn cmap_breaks(records: &[(u16, u16, Vec<u8>)]) -> Vec<&'static str> {
    truetype_breaks(b"cmap", |table| *table = cmap(records))
}

#[test]
fn encoding_records_out_of_platform_order_fail() {
    assert_eq!(
        cmap_breaks(&[(3, 1, format4(0)), (0, 3, format4(0))]),
        ["cmap/encoding-records-sorted"]
    );
}

#[test]
fn encoding_records_out_of_language_order_fail() {
    assert_eq!(
        cmap_breaks(&[(1, 0, format6(2)), (1, 0, format6(1))]),
        ["cmap/encoding-records-sorted"]
    );
}

#[test]
fn encoding_records_in_language_order_pass() {
    assert_eq!(cmap_breaks(&[(1, 0, format6(1)), (1, 0, format6(2))]), NONE);
}

#[test]
fn a_repeated_encoding_record_fails() {
    assert_eq!(
        cmap_breaks(&[(3, 1, format4(0)), (3, 1, format4(0))]),
        ["cmap/encoding-records-sorted"]
    );
}

#[test]
fn a_cmap_that_ends_inside_its_records_is_undecided() {
    let mut tables = truetype();
    table(&mut tables, b"cmap").truncate(10);
    assert!(matches!(
        outcome(&truetype_font(tables), "cmap/encoding-records-sorted"),
        Outcome::Undecided(_)
    ));
}

#[test]
fn a_font_collection_is_not_supported() {
    assert_eq!(
        check(b"ttcf\0\x01\0\0\0\0\0\0").unwrap_err(),
        ContainerError::Unsupported("font collection")
    );
}

#[test]
fn a_file_that_ends_inside_its_directory_is_an_error() {
    let mut font = good_font();
    font.truncate(40);
    assert_eq!(check(&font).unwrap_err(), ContainerError::Truncated);
}

#[test]
fn tables_that_overlap_fail() {
    let mut font = good_font();
    let from = u32_at(&font, record(&font, b"hmtx") + 8);
    let at = record(&font, b"hhea") + 8;
    // 'hhea' is 36 bytes and 'hmtx' 8: put 'hmtx' inside 'hhea'.
    let hhea = u32_at(&font, at);
    let hmtx = record(&font, b"hmtx") + 8;
    put_u32(&mut font, hmtx, hhea);
    assert_ne!(from, hhea);
    fix_checksums(&mut font);
    // The advance widths are now what 'hhea' starts with.
    assert_eq!(
        failures(&font),
        ["sfnt/tables-overlap", "hhea/advance-width-max"]
    );
}
