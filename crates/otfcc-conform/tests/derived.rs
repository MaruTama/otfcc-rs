//! Rules about values one table derives from the glyphs: each fails on a
//! font broken in the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use support::*;

const NONE: [&str; 0] = [];

/// The tables of a font of a glyph 100 units wide, an empty glyph and a
/// glyph 60 units wide, each with an advance width and a left side
/// bearing, and the values of 'hhea' that follow from them.
fn tables() -> Tables {
    let mut tables = truetype_of(
        &[
            simple(&[&[(10, 0, true), (110, 0, true), (60, 80, true)]]),
            Vec::new(),
            simple(&[&[(-5, -20, true), (55, 0, true), (30, 90, true)]]),
        ],
        0,
    );
    // Advance width and left side bearing: 120 and 10, 300 and 0 for the
    // empty glyph, then a bearing of 5 with the last advance width.
    *table(&mut tables, b"hmtx") = words(&[120, 10, 300, 0, 5]);
    let hhea = table(&mut tables, b"hhea");
    put_u16(hhea, 10, 300);
    put_u16(hhea, 12, 5);
    put_u16(hhea, 14, 10);
    put_u16(hhea, 16, 110);
    tables
}

fn breaks(tag: &[u8; 4], at: usize, value: i16) -> Vec<&'static str> {
    let mut tables = tables();
    put_u16(table(&mut tables, tag), at, value.cast_unsigned());
    failures(&truetype_font(tables))
}

#[test]
fn values_that_follow_from_the_glyphs_pass() {
    assert_eq!(failures(&truetype_font(tables())), NONE);
}

#[test]
fn a_font_bounding_box_that_is_not_that_of_the_glyphs_fails() {
    for (at, value) in [(36, -6), (38, -21), (40, 111), (42, 91)] {
        assert_eq!(
            breaks(b"head", at, value),
            ["head/bounding-box"],
            "the field at {at}"
        );
    }
}

#[test]
fn an_advance_width_max_that_is_not_the_widest_fails() {
    assert_eq!(breaks(b"hhea", 10, 120), ["hhea/advance-width-max"]);
}

#[test]
fn a_min_left_side_bearing_that_counts_an_empty_glyph_fails() {
    assert_eq!(breaks(b"hhea", 12, 0), ["hhea/min-left-side-bearing"]);
}

#[test]
fn a_min_right_side_bearing_that_is_not_the_smallest_fails() {
    assert_eq!(breaks(b"hhea", 14, 0), ["hhea/min-right-side-bearing"]);
}

#[test]
fn an_x_max_extent_that_is_not_the_largest_fails() {
    assert_eq!(breaks(b"hhea", 16, 100), ["hhea/x-max-extent"]);
}
