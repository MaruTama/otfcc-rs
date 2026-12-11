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
        breaks(4, |os2| put_u16(os2, 26, 0xFFFF)),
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
