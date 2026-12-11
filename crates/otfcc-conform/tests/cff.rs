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
