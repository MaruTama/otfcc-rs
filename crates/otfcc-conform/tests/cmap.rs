//! Rules of the `cmap` chapter about the subtables: each fails on a font
//! broken in the one way it names.
#![allow(clippy::unwrap_used)]

mod support;

use otfcc_conform::Outcome;
use support::*;

const NONE: [&str; 0] = [];

type Records = Vec<(u16, u16, Vec<u8>)>;

fn breaks(records: &[(u16, u16, Vec<u8>)]) -> Vec<&'static str> {
    truetype_breaks(b"cmap", |table| *table = cmap(records))
}

fn changed(mut subtable: Vec<u8>, change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    change(&mut subtable);
    subtable
}

fn full() -> Vec<u8> {
    grouped(12, &[(0x41, 0x42, 1), (0x1F600, 0x1F600, 1)])
}

fn sequences() -> Vec<u8> {
    format14(&[
        (0xFE00, vec![(0x41, 1), (0x50, 0)], vec![]),
        (0xE0100, vec![(0x41, 0)], vec![(0x4E00, 1), (0x4E01, 1)]),
    ])
}

/// Subtables of every format the Unicode and Windows platforms use.
fn every_format() -> Records {
    vec![
        (0, 3, format4(0)),
        (0, 4, full()),
        (0, 5, sequences()),
        (0, 6, grouped(13, &[(0, 0xFFFF, 1), (0x10000, 0x10FFFF, 1)])),
        (1, 0, format6(0)),
        (3, 1, format4(0)),
        (3, 10, full()),
    ]
}

/// What the font breaks after `change` to the subtable at `index` of
/// [`every_format`].
fn breaks_at(index: usize, change: impl FnOnce(&mut Vec<u8>)) -> Vec<&'static str> {
    let mut records = every_format();
    change(&mut records[index].2);
    breaks(&records)
}

#[test]
fn subtables_of_every_format_pass() {
    assert_eq!(breaks(&every_format()), NONE);
    assert_eq!(
        breaks(&[
            (0, 3, format6(0)),
            (0, 4, format10()),
            (2, 1, grouped(8, &[(0x41, 0x42, 1), (0x50, 0x50, 1)])),
        ]),
        NONE
    );
}

#[test]
fn a_format_14_subtable_under_another_encoding_fails() {
    assert_eq!(
        breaks(&[
            (0, 3, format4(0)),
            (0, 6, grouped(13, &[(0, 0x0100_0000, 1)])),
            (3, 1, format4(0)),
            (3, 12, sequences())
        ]),
        ["cmap/format-14-encoding"]
    );
}

#[test]
fn unicode_encoding_3_with_format_12_fails() {
    assert_eq!(
        breaks(&[(0, 3, full()), (3, 1, format4(0))]),
        ["cmap/unicode-bmp-format"]
    );
}

#[test]
fn unicode_encoding_4_with_format_4_fails() {
    assert_eq!(
        breaks(&[(0, 4, format4(0)), (3, 1, format4(0))]),
        ["cmap/unicode-full-format"]
    );
}

#[test]
fn unicode_encoding_5_with_format_4_fails() {
    assert_eq!(
        breaks(&[(0, 5, format4(0)), (3, 1, format4(0))]),
        ["cmap/unicode-sequences-format"]
    );
}

#[test]
fn unicode_encoding_6_with_format_12_fails() {
    assert_eq!(
        breaks(&[(0, 6, full()), (3, 1, format4(0))]),
        ["cmap/format-13-encoding"]
    );
}

#[test]
fn format_13_under_another_encoding_fails() {
    assert_eq!(
        breaks(&[(3, 1, format4(0)), (4, 0, grouped(13, &[(0, 0xFF, 1)]))]),
        ["cmap/format-13-encoding"]
    );
}

#[test]
fn a_language_outside_the_macintosh_platform_fails() {
    assert_eq!(
        breaks(&[(0, 3, format4(1)), (3, 1, format4(0))]),
        ["cmap/language-zero"]
    );
    assert_eq!(
        breaks_at(6, |subtable| put_u32(subtable, 8, 1)),
        ["cmap/language-zero"]
    );
}

#[test]
fn a_reserved_windows_encoding_fails() {
    for encoding in [7, 8, 9] {
        assert_eq!(
            breaks(&[(3, 1, format4(0)), (3, encoding, format6(0))]),
            ["cmap/windows-encoding-reserved"],
            "encoding {encoding}"
        );
    }
}

#[test]
fn windows_encoding_1_with_format_6_fails() {
    assert_eq!(breaks(&[(3, 1, format6(0))]), ["cmap/windows-bmp-format"]);
}

#[test]
fn windows_encoding_10_with_format_10_fails() {
    assert_eq!(
        breaks(&[(3, 1, format4(0)), (3, 10, format10())]),
        ["cmap/windows-full-format"]
    );
}

#[test]
fn a_custom_encoding_past_255_fails() {
    assert_eq!(
        breaks(&[(3, 1, format4(0)), (4, 256, format6(0))]),
        ["cmap/custom-encoding-range"]
    );
    assert_eq!(breaks(&[(3, 1, format4(0)), (4, 255, format6(0))]), NONE);
}

#[test]
fn a_subtable_longer_than_the_table_fails() {
    assert_eq!(
        breaks_at(6, |subtable| put_u32(subtable, 4, 400)),
        ["cmap/subtable-in-table"]
    );
    assert_eq!(
        breaks_at(5, |subtable| put_u16(subtable, 2, 4000)),
        ["cmap/subtable-in-table"]
    );
}

#[test]
fn a_format_4_reserved_pad_that_is_not_zero_fails() {
    assert_eq!(
        breaks_at(0, |subtable| put_u16(subtable, 18, 1)),
        ["cmap/format-4-reserved-pad"]
    );
}

#[test]
fn a_format_4_subtable_without_the_closing_segment_fails() {
    assert_eq!(
        breaks_at(0, |subtable| put_u16(subtable, 16, 0xFFFE)),
        ["cmap/format-4-last-segment"]
    );
    assert_eq!(
        breaks_at(0, |subtable| put_u16(subtable, 22, 0xFFFE)),
        // The segment now maps U+FFFE, which the format 12 subtable lacks.
        ["cmap/format-4-last-segment", "cmap/32-bit-superset"]
    );
}

#[test]
fn format_4_search_fields_that_do_not_follow_the_segment_count_fail() {
    for at in [8, 10, 12] {
        assert_eq!(
            breaks_at(0, |subtable| put_u16(subtable, at, 2)),
            ["cmap/format-4-search-fields"],
            "the field at {at}"
        );
    }
}

/// A format 4 subtable of three segments that end at `ends`.
fn three_segments(ends: [u16; 3]) -> Vec<u8> {
    let [a, b, c] = ends;
    words(&[4, 40, 0, 6, 4, 1, 2, a, b, c, 0, a, b, c, 1, 1, 1, 0, 0, 0])
}

#[test]
fn format_4_segments_out_of_order_fail() {
    assert_eq!(
        breaks(&[
            (0, 3, three_segments([0x50, 0x41, 0xFFFF])),
            (3, 1, format4(0))
        ]),
        ["cmap/format-4-segments-sorted"]
    );
    assert_eq!(
        breaks(&[
            (0, 3, three_segments([0x41, 0x50, 0xFFFF])),
            (3, 1, format4(0))
        ]),
        NONE
    );
}

#[test]
fn an_odd_format_4_segment_count_is_undecided() {
    let mut tables = truetype();
    *table(&mut tables, b"cmap") = cmap(&[
        (
            0,
            3,
            changed(format4(0), |subtable| put_u16(subtable, 6, 5)),
        ),
        (3, 1, format4(0)),
    ]);
    assert!(matches!(
        outcome(&truetype_font(tables), "cmap/format-4-last-segment"),
        Outcome::Undecided(_)
    ));
}

#[test]
fn a_reserved_field_that_is_not_zero_fails() {
    assert_eq!(
        breaks_at(1, |subtable| put_u16(subtable, 2, 1)),
        ["cmap/reserved-zero"]
    );
    assert_eq!(
        breaks(&[(
            0,
            4,
            changed(format10(), |subtable| put_u16(subtable, 2, 1))
        )]),
        ["cmap/reserved-zero"]
    );
}

#[test]
fn groups_out_of_order_fail() {
    for format in [8, 12] {
        assert_eq!(
            breaks(&[(2, 1, grouped(format, &[(0x50, 0x51, 1), (0x41, 0x42, 1)]))]),
            ["cmap/groups-sorted"],
            "format {format}"
        );
    }
}

#[test]
fn groups_that_overlap_fail() {
    assert_eq!(
        breaks(&[(2, 1, grouped(12, &[(0x41, 0x50, 1), (0x50, 0x51, 1)]))]),
        ["cmap/groups-sorted"]
    );
}

#[test]
fn a_group_that_ends_inside_the_subtable_is_undecided() {
    let mut tables = truetype();
    *table(&mut tables, b"cmap") = cmap(&[(
        2,
        1,
        changed(grouped(12, &[(0x41, 0x42, 1)]), |subtable| {
            put_u32(subtable, 12, 900);
        }),
    )]);
    assert!(matches!(
        outcome(&truetype_font(tables), "cmap/groups-sorted"),
        Outcome::Undecided(_)
    ));
}

fn sequences_break(selectors: &[Selector]) -> Vec<&'static str> {
    breaks(&[
        (0, 3, format4(0)),
        (0, 5, format14(selectors)),
        (0, 6, grouped(13, &[(0, 0x0100_0000, 1)])),
        (3, 1, format4(0)),
    ])
}

#[test]
fn variation_selectors_out_of_order_fail() {
    assert_eq!(
        sequences_break(&[
            (0xE0100, vec![(0x41, 0)], vec![]),
            (0xFE00, vec![(0x41, 0)], vec![]),
        ]),
        ["cmap/variation-selectors-sorted"]
    );
}

#[test]
fn a_repeated_variation_selector_fails() {
    assert_eq!(
        sequences_break(&[
            (0xFE00, vec![(0x41, 0)], vec![]),
            (0xFE00, vec![(0x42, 0)], vec![]),
        ]),
        ["cmap/variation-selectors-unique"]
    );
}

#[test]
fn a_default_uvs_range_past_24_bits_fails() {
    assert_eq!(
        sequences_break(&[(0xFE00, vec![(0xFF_FFFF, 1)], vec![])]),
        ["cmap/default-uvs-range-limit"]
    );
    assert_eq!(
        sequences_break(&[(0xFE00, vec![(0xFF_FFFE, 1)], vec![])]),
        NONE
    );
}

#[test]
fn default_uvs_ranges_out_of_order_fail() {
    assert_eq!(
        sequences_break(&[(0xFE00, vec![(0x50, 0), (0x41, 0)], vec![])]),
        ["cmap/default-uvs-ranges-sorted"]
    );
}

#[test]
fn default_uvs_ranges_that_overlap_fail() {
    assert_eq!(
        sequences_break(&[(0xFE00, vec![(0x41, 2), (0x43, 0)], vec![])]),
        ["cmap/default-uvs-ranges-overlap"]
    );
    assert_eq!(
        sequences_break(&[(0xFE00, vec![(0x41, 2), (0x44, 0)], vec![])]),
        NONE
    );
}

#[test]
fn non_default_uvs_mappings_out_of_order_fail() {
    assert_eq!(
        sequences_break(&[(0xFE00, vec![], vec![(0x50, 1), (0x41, 1)])]),
        ["cmap/non-default-uvs-sorted"]
    );
}

#[test]
fn a_repeated_non_default_uvs_mapping_fails() {
    assert_eq!(
        sequences_break(&[(0xFE00, vec![], vec![(0x41, 1), (0x41, 1)])]),
        ["cmap/non-default-uvs-unique"]
    );
}

#[test]
fn a_uvs_table_past_the_end_of_the_table_is_undecided() {
    let mut tables = truetype();
    let subtable = changed(format14(&[(0xFE00, vec![(0x41, 0)], vec![])]), |subtable| {
        put_u32(subtable, 13, 9000);
    });
    *table(&mut tables, b"cmap") = cmap(&[(0, 5, subtable)]);
    assert!(matches!(
        outcome(&truetype_font(tables), "cmap/default-uvs-ranges-sorted"),
        Outcome::Undecided(_)
    ));
}

#[test]
fn unicode_subtables_of_formats_4_and_6_fail() {
    assert_eq!(
        breaks(&[(0, 3, format6(0)), (3, 1, format4(0))]),
        ["cmap/unicode-16-bit-formats"]
    );
    assert_eq!(breaks(&[(1, 0, format6(0)), (3, 1, format4(0))]), NONE);
}

#[test]
fn unicode_subtables_of_formats_10_and_12_fail() {
    assert_eq!(
        breaks(&[(0, 4, format10()), (3, 1, format4(0)), (3, 10, full())]),
        ["cmap/unicode-32-bit-formats"]
    );
}

#[test]
fn a_32_bit_subtable_without_a_character_of_the_16_bit_one_fails() {
    assert_eq!(
        breaks(&[(0, 3, format4(0)), (0, 4, grouped(12, &[(0x50, 0x51, 1)]))]),
        ["cmap/32-bit-superset"]
    );
    assert_eq!(
        breaks(&[(0, 3, format4(0)), (0, 4, grouped(12, &[(0x41, 0x41, 0)]))]),
        ["cmap/32-bit-superset"]
    );
    assert_eq!(
        breaks(&[(0, 3, format6(0)), (0, 4, grouped(12, &[(0x40, 0x41, 0)]))]),
        NONE
    );
}

#[test]
fn a_default_uvs_character_no_unicode_subtable_has_fails() {
    assert_eq!(
        breaks(&[
            (0, 3, format4(0)),
            (0, 5, format14(&[(0xFE00, vec![(0x41, 1)], vec![])])),
            (3, 1, format4(0)),
        ]),
        ["cmap/default-uvs-in-unicode"]
    );
}

#[test]
fn the_characters_of_a_format_4_subtable_with_a_glyph_array_are_read() {
    // One segment for U+0041 and U+0042 through the glyph array, which
    // gives the first no glyph, and the closing segment.
    let subtable = words(&[
        4, 36, 0, 4, 4, 1, 0, 0x42, 0xFFFF, 0, 0x41, 0xFFFF, 0, 1, 4, 0, 0, 1,
    ]);
    let uvs = |code: u32| format14(&[(0xFE00, vec![(code, 0)], vec![])]);
    assert_eq!(breaks(&[(0, 3, subtable.clone()), (0, 5, uvs(0x42))]), NONE);
    assert_eq!(
        breaks(&[(0, 3, subtable), (0, 5, uvs(0x41))]),
        ["cmap/default-uvs-in-unicode"]
    );
}
