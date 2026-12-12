//! Rules of the `gasp` and `cvt` chapters: each fails on a font broken in
//! the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use otfcc_conform::Outcome;
use support::*;

const NONE: [&str; 0] = [];

/// What a font with the table `tag` of `words` breaks.
fn breaks(tag: &[u8; 4], table: Vec<u8>) -> Vec<&'static str> {
    let mut tables = truetype();
    tables.push((*tag, table));
    failures(&truetype_font(tables))
}

fn gasp(values: &[u16]) -> Vec<&'static str> {
    breaks(b"gasp", words(values))
}

#[test]
fn a_gasp_table_of_sorted_ranges_passes() {
    assert_eq!(gasp(&[1, 2, 8, 0x000A, 0xFFFF, 0x000F]), NONE);
    assert_eq!(gasp(&[0, 1, 0xFFFF, 0x0003]), NONE);
}

#[test]
fn a_gasp_version_other_than_0_and_1_fails() {
    assert_eq!(gasp(&[2, 1, 0xFFFF, 0x0003]), ["gasp/version"]);
}

#[test]
fn a_gasp_table_too_short_for_its_ranges_fails() {
    let font = {
        let mut tables = truetype();
        tables.push((*b"gasp", words(&[1, 2, 8, 2, 0xFFFF])));
        truetype_font(tables)
    };
    assert_eq!(failures(&font), ["gasp/length"]);
    assert!(matches!(
        outcome(&font, "gasp/ranges-sorted"),
        Outcome::Undecided(_)
    ));
}

#[test]
fn gasp_ranges_that_do_not_increase_fail() {
    assert_eq!(
        gasp(&[1, 3, 16, 1, 8, 2, 0xFFFF, 3]),
        ["gasp/ranges-sorted"]
    );
    assert_eq!(gasp(&[1, 3, 8, 1, 8, 2, 0xFFFF, 3]), ["gasp/ranges-sorted"]);
}

#[test]
fn a_last_gasp_range_below_0xffff_fails() {
    assert_eq!(gasp(&[1, 2, 8, 2, 16, 3]), ["gasp/last-range-sentinel"]);
}

#[test]
fn a_reserved_gasp_flag_fails() {
    assert_eq!(gasp(&[1, 1, 0xFFFF, 0x0010]), ["gasp/behavior-reserved"]);
    assert_eq!(gasp(&[1, 1, 0xFFFF, 0x8000]), ["gasp/behavior-reserved"]);
}

#[test]
fn a_version_1_gasp_flag_in_version_0_fails() {
    for flag in [0x0004, 0x0008] {
        assert_eq!(gasp(&[0, 1, 0xFFFF, flag]), ["gasp/version-1-flags"]);
    }
}

#[test]
fn a_cvt_table_of_odd_length_fails() {
    assert_eq!(breaks(b"cvt ", vec![0; 6]), NONE);
    assert_eq!(breaks(b"cvt ", vec![0; 5]), ["cvt/length"]);
}

#[test]
fn a_font_without_the_tables_is_not_checked() {
    let font = truetype_font(truetype());
    for rule in ["gasp/version", "cvt/length"] {
        assert!(matches!(outcome(&font, rule), Outcome::NotApplicable(_)));
    }
}
