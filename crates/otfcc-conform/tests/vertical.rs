//! Rules of the `vhea` and `vmtx` chapters: each fails on a font broken
//! in the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use otfcc_conform::Outcome;
use support::*;

const NONE: [&str; 0] = [];

/// The tables of a font of a glyph 80 units high, an empty glyph and a
/// glyph 110 units high, with the vertical metrics of each and the values
/// of 'vhea' that follow from them.
fn tables() -> Tables {
    let mut tables = truetype_of(
        &[
            simple(&[&[(0, 0, true), (100, 0, true), (50, 80, true)]]),
            Vec::new(),
            simple(&[&[(0, -20, true), (60, 0, true), (30, 90, true)]]),
        ],
        0,
    );
    // Advance height and top side bearing: 1000 and 20, 900 and 0 for the
    // empty glyph, then a bearing of 30 with the last advance height.
    add_vertical(&mut tables, words(&[1000, 20, 900, 0, 30]));
    let vhea = table(&mut tables, b"vhea");
    put_u16(vhea, 10, 1000);
    put_u16(vhea, 12, 20);
    put_u16(vhea, 14, 760);
    put_u16(vhea, 16, 140);
    tables
}

fn breaks(tag: &[u8; 4], change: impl FnOnce(&mut Vec<u8>)) -> Vec<&'static str> {
    let mut tables = tables();
    change(table(&mut tables, tag));
    failures(&truetype_font(tables))
}

fn field_breaks(at: usize, value: u16) -> Vec<&'static str> {
    breaks(b"vhea", |vhea| put_u16(vhea, at, value))
}

#[test]
fn vertical_tables_that_agree_pass() {
    assert_eq!(failures(&truetype_font(tables())), NONE);
}

#[test]
fn a_version_other_than_1_0_and_1_1_fails() {
    assert_eq!(breaks(b"vhea", |vhea| put_u32(vhea, 0, 0x0001_0000)), NONE);
    assert_eq!(
        breaks(b"vhea", |vhea| put_u32(vhea, 0, 0x0002_0000)),
        ["vhea/version"]
    );
}

#[test]
fn a_line_gap_in_version_1_0_fails() {
    assert_eq!(
        breaks(b"vhea", |vhea| {
            put_u32(vhea, 0, 0x0001_0000);
            put_u16(vhea, 8, 5);
        }),
        ["vhea/line-gap-reserved"]
    );
    assert_eq!(field_breaks(8, 5), NONE);
}

#[test]
fn a_reserved_field_that_is_not_zero_fails() {
    for at in [24, 26, 28, 30] {
        assert_eq!(field_breaks(at, 1), ["vhea/reserved-zero"], "offset {at}");
    }
    assert_eq!(field_breaks(32, 1), ["vhea/metric-data-format"]);
}

#[test]
fn an_advance_height_max_that_is_not_the_largest_fails() {
    assert_eq!(field_breaks(10, 900), ["vhea/advance-height-max"]);
}

#[test]
fn a_min_top_side_bearing_that_no_reading_gives_fails() {
    assert_eq!(field_breaks(12, 5), ["vhea/min-top-side-bearing"]);
    // The smallest of every glyph, the empty one included.
    assert_eq!(field_breaks(12, 0), NONE);
}

#[test]
fn a_min_bottom_side_bearing_that_is_not_the_smallest_fails() {
    assert_eq!(field_breaks(14, 900), ["vhea/min-bottom-side-bearing"]);
}

#[test]
fn a_y_max_extent_that_is_not_the_largest_fails() {
    assert_eq!(field_breaks(16, 100), ["vhea/y-max-extent"]);
}

#[test]
fn a_vmtx_table_too_short_for_the_glyphs_fails() {
    assert_eq!(breaks(b"vmtx", |vmtx| vmtx.truncate(8)), ["vmtx/length"]);
}

#[test]
fn a_vmtx_table_without_a_long_metric_fails() {
    let mut tables = tables();
    put_u16(table(&mut tables, b"vhea"), 34, 0);
    *table(&mut tables, b"vmtx") = words(&[0, 0, 0]);
    let font = truetype_font(tables);
    assert_eq!(failures(&font), ["vmtx/one-entry-required"]);
    assert!(matches!(
        outcome(&font, "vhea/advance-height-max"),
        Outcome::Undecided(_)
    ));
}

#[test]
fn one_vertical_table_without_the_other_fails() {
    for tag in [b"vhea", b"vmtx"] {
        let mut tables = tables();
        remove(&mut tables, tag);
        assert_eq!(
            failures(&truetype_font(tables)),
            ["vmtx/requires-vhea"],
            "without {}",
            String::from_utf8_lossy(tag)
        );
    }
}

#[test]
fn a_font_without_vertical_tables_is_not_checked() {
    let font = truetype_font(truetype());
    for rule in ["vhea/version", "vmtx/length", "vmtx/requires-vhea"] {
        assert!(matches!(outcome(&font, rule), Outcome::NotApplicable(_)));
    }
}
