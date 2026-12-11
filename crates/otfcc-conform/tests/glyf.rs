//! Rules of the `glyf` chapter: each fails on a font broken in the one way
//! it names.
#![allow(clippy::unwrap_used)]

mod support;

use otfcc_conform::Outcome;
use support::*;

const NONE: [&str; 0] = [];

const XY: u16 = 0x2;

fn triangle() -> Vec<u8> {
    simple(&[&[(0, 0, true), (100, 0, true), (50, 80, false)]])
}

/// A triangle, an empty glyph and a composite of the triangle.
fn glyphs() -> Vec<Vec<u8>> {
    vec![triangle(), Vec::new(), composite(&[(XY, 0)])]
}

fn breaks(glyphs: &[Vec<u8>], depth: u16) -> Vec<&'static str> {
    failures(&truetype_font(truetype_of(glyphs, depth)))
}

/// What the font breaks after `change` to the glyph at `index` of
/// [`glyphs`].
fn breaks_at(index: usize, change: impl FnOnce(&mut Vec<u8>)) -> Vec<&'static str> {
    let mut glyphs = glyphs();
    change(&mut glyphs[index]);
    breaks(&glyphs, 1)
}

/// What the font breaks whose last glyph is a composite of `components`.
fn composite_breaks(components: &[(u16, u16)]) -> Vec<&'static str> {
    breaks(&[triangle(), Vec::new(), composite(components)], 1)
}

#[test]
fn simple_and_composite_glyphs_pass() {
    assert_eq!(breaks(&glyphs(), 1), NONE);
}

#[test]
fn a_glyph_of_only_a_header_passes() {
    assert_eq!(breaks(&[vec![0; 10], triangle()], 0), NONE);
}

#[test]
fn glyf_without_loca_fails() {
    let mut tables = truetype();
    remove(&mut tables, b"loca");
    assert_eq!(failures(&truetype_font(tables)), ["glyf/requires-loca"]);
}

#[test]
fn a_composite_glyph_with_another_negative_count_fails() {
    assert_eq!(
        breaks_at(2, |glyph| put_u16(glyph, 0, 0xFFFE)),
        ["glyf/composite-contours"]
    );
}

#[test]
fn a_bounding_box_that_is_not_that_of_the_points_fails() {
    for at in [2, 4, 6, 8] {
        assert_eq!(
            breaks_at(0, |glyph| put_u16(glyph, at, 7)),
            ["glyf/bounding-box"],
            "the field at {at}"
        );
    }
}

#[test]
fn end_points_that_do_not_increase_fail() {
    assert_eq!(
        breaks_at(0, |glyph| {
            *glyph = simple(&[
                &[(0, 0, true), (100, 0, true), (50, 80, true)],
                &[(9, 9, true)],
            ]);
            put_u16(glyph, 10, 3);
        }),
        ["glyf/end-points-increasing"]
    );
}

#[test]
fn a_simple_glyph_cut_short_fails() {
    assert_eq!(
        breaks_at(0, |glyph| glyph.truncate(glyph.len() - 2)),
        ["glyf/description-in-block"]
    );
}

#[test]
fn a_composite_glyph_cut_short_fails() {
    assert_eq!(
        breaks_at(2, |glyph| glyph.truncate(glyph.len() - 2)),
        ["glyf/description-in-block"]
    );
}

#[test]
fn a_block_shorter_than_a_header_fails() {
    assert_eq!(
        breaks_at(1, |glyph| *glyph = vec![0; 4]),
        ["glyf/description-in-block"]
    );
}

/// Where the flags of [`triangle`] start.
const FLAGS: usize = 14;

#[test]
fn the_overlap_flag_on_a_later_point_only_fails() {
    assert_eq!(
        breaks_at(0, |glyph| glyph[FLAGS + 1] |= 0x40),
        ["glyf/overlap-simple-first"]
    );
    assert_eq!(breaks_at(0, |glyph| glyph[FLAGS] |= 0x40), NONE);
}

#[test]
fn the_reserved_bit_of_a_point_flag_fails() {
    assert_eq!(
        breaks_at(0, |glyph| glyph[FLAGS + 2] |= 0x80),
        ["glyf/simple-flags-reserved"]
    );
}

#[test]
fn a_composite_glyph_of_itself_fails() {
    assert_eq!(composite_breaks(&[(XY, 2)]), ["glyf/composite-acyclic"]);
}

#[test]
fn composite_glyphs_of_each_other_fail() {
    assert_eq!(
        breaks(
            &[triangle(), composite(&[(XY, 2)]), composite(&[(XY, 1)])],
            1
        ),
        ["glyf/composite-acyclic"]
    );
}

#[test]
fn a_component_the_font_does_not_have_fails() {
    assert_eq!(composite_breaks(&[(XY, 3)]), ["glyf/composite-acyclic"]);
}

#[test]
fn the_depth_of_a_cycle_is_undecided() {
    let font = truetype_font(truetype_of(&[triangle(), composite(&[(XY, 1)])], 1));
    assert!(matches!(
        outcome(&font, "glyf/max-component-depth"),
        Outcome::Undecided(_)
    ));
}

#[test]
fn a_component_depth_that_is_not_that_of_the_glyphs_fails() {
    assert_eq!(breaks(&glyphs(), 0), ["glyf/max-component-depth"]);
    assert_eq!(breaks(&glyphs(), 2), ["glyf/max-component-depth"]);
    assert_eq!(
        breaks(&[triangle(), Vec::new()], 1),
        ["glyf/max-component-depth"]
    );
}

#[test]
fn nested_composite_glyphs_fail() {
    let glyphs = [
        triangle(),
        composite(&[(XY, 0)]),
        composite(&[(XY, 1), (XY, 0)]),
    ];
    assert_eq!(breaks(&glyphs, 2), ["glyf/composites-not-nested"]);
    assert_eq!(
        breaks(&glyphs, 1),
        ["glyf/max-component-depth", "glyf/composites-not-nested"]
    );
}

#[test]
fn the_overlap_flag_on_a_later_component_only_fails() {
    assert_eq!(
        composite_breaks(&[(XY, 0), (XY | 0x400, 0)]),
        ["glyf/overlap-compound-first"]
    );
    assert_eq!(composite_breaks(&[(XY | 0x400, 0), (XY, 0)]), NONE);
}

#[test]
fn a_reserved_bit_of_the_component_flags_fails() {
    for bit in [0x10, 0x2000, 0x4000, 0x8000] {
        assert_eq!(
            composite_breaks(&[(XY | bit, 0)]),
            ["glyf/composite-flags-reserved"],
            "bit 0x{bit:04X}"
        );
    }
}

#[test]
fn a_first_component_placed_by_points_fails() {
    assert_eq!(composite_breaks(&[(0, 0)]), ["glyf/first-component-offset"]);
    assert_eq!(composite_breaks(&[(XY, 0), (0, 0)]), NONE);
}

#[test]
fn two_transformation_flags_fail() {
    for flags in [0x48, 0x88, 0xC0] {
        assert_eq!(
            composite_breaks(&[(XY | flags, 0)]),
            ["glyf/transform-flags-exclusive"],
            "flags 0x{flags:02X}"
        );
    }
    for flags in [0x8, 0x40, 0x80, 0x1] {
        assert_eq!(
            composite_breaks(&[(XY | flags, 0)]),
            NONE,
            "flags 0x{flags:02X}"
        );
    }
}

#[test]
fn both_component_offset_flags_fail() {
    assert_eq!(
        composite_breaks(&[(XY | 0x1800, 0)]),
        ["glyf/component-offset-flags"]
    );
    assert_eq!(composite_breaks(&[(XY | 0x800, 0)]), NONE);
}

#[test]
fn composite_instructions_past_the_block_fail() {
    assert_eq!(
        composite_breaks(&[(XY | 0x100, 0)]),
        ["glyf/description-in-block"]
    );
}
