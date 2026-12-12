//! Rules about the fields of `maxp` that follow from the glyphs: each
//! fails on a font broken in the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use support::*;

const NONE: [&str; 0] = [];

const XY: u16 = 0x2;

/// A triangle with two bytes of instructions.
fn triangle() -> Vec<u8> {
    let mut glyph = simple(&[&[(0, 0, true), (100, 0, true), (50, 80, true)]]);
    put_u16(&mut glyph, 12, 2);
    glyph.splice(14..14, [0x4B, 0x4B]);
    glyph
}

/// Two contours of three points each.
fn pair() -> Vec<u8> {
    simple(&[
        &[(0, 0, true), (10, 0, true), (5, 8, true)],
        &[(20, 0, true), (30, 0, true), (25, 8, true)],
    ])
}

/// The triangle, the pair, a composite of both, and a composite of that
/// composite and the triangle twice: 15 points in 5 contours.
fn tables() -> Tables {
    truetype_of(
        &[
            triangle(),
            pair(),
            composite(&[(XY, 0), (XY, 1)]),
            composite(&[(XY, 2), (XY, 0), (XY, 0)]),
        ],
        2,
    )
}

/// What the font of `tables` breaks, other than by nesting composite
/// glyphs: the nesting is here to see that the points of a component's
/// components are counted.
fn found(tables: Tables) -> Vec<&'static str> {
    let mut failures = failures(&truetype_font(tables));
    failures.retain(|rule| *rule != "glyf/composites-not-nested");
    failures
}

fn breaks(at: usize, value: u16) -> Vec<&'static str> {
    let mut tables = tables();
    put_u16(table(&mut tables, b"maxp"), at, value);
    found(tables)
}

#[test]
fn a_profile_that_follows_from_the_glyphs_passes() {
    let mut tables = tables();
    assert_eq!(found(tables.clone()), NONE);
    let maxp = table(&mut tables, b"maxp");
    let fields = [6, 8, 10, 12, 26, 28].map(|at| u16_at(maxp, at));
    assert_eq!(fields, [6, 2, 15, 5, 2, 3]);
}

#[test]
fn a_field_that_is_not_the_largest_of_the_glyphs_fails() {
    for (at, rule) in [
        (6, "maxp/max-points"),
        (8, "maxp/max-contours"),
        (10, "maxp/max-composite-points"),
        (12, "maxp/max-composite-contours"),
        (28, "maxp/max-component-elements"),
    ] {
        let stated = u16_at(table(&mut tables(), b"maxp"), at);
        assert_eq!(breaks(at, stated + 1), [rule], "one too many");
        assert_eq!(breaks(at, stated - 1), [rule], "one too few");
    }
}

#[test]
fn an_instruction_size_smaller_than_that_of_a_glyph_fails() {
    assert_eq!(breaks(26, 1), ["maxp/max-size-of-instructions"]);
    // Font compilers count the 'fpgm' and 'prep' programs too.
    assert_eq!(breaks(26, 300), NONE);
}
