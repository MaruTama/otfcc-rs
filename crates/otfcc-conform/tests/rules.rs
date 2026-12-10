//! Each rule fails on a font broken in the one way the rule names, and
//! passes on the font it was broken from.
#![allow(clippy::unwrap_used)]

use otfcc_conform::{ContainerError, Outcome, check};

fn u16_at(font: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([font[at], font[at + 1]])
}

fn u32_at(font: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]])
}

fn put_u16(font: &mut [u8], at: usize, value: u16) {
    font[at..at + 2].copy_from_slice(&value.to_be_bytes());
}

fn put_u32(font: &mut [u8], at: usize, value: u32) {
    font[at..at + 4].copy_from_slice(&value.to_be_bytes());
}

fn sum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// Where the record of `tag` starts in the table directory.
fn record(font: &[u8], tag: &[u8; 4]) -> usize {
    (0..usize::from(u16_at(font, 4)))
        .map(|i| 12 + 16 * i)
        .find(|&at| &font[at..at + 4] == tag)
        .unwrap()
}

fn table_offset(font: &[u8], tag: &[u8; 4]) -> usize {
    u32_at(font, record(font, tag) + 8) as usize
}

/// Sets `checksumAdjustment` to the value the rest of the file calls for.
fn fix_adjustment(font: &mut [u8]) {
    let at = table_offset(font, b"head") + 8;
    put_u32(font, at, 0);
    let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(sum(font));
    put_u32(font, at, adjustment);
}

/// Sets every table record's checksum, then `checksumAdjustment`.
fn fix_checksums(font: &mut [u8]) {
    let head = table_offset(font, b"head") + 8;
    put_u32(font, head, 0);
    for i in 0..usize::from(u16_at(font, 4)) {
        let at = 12 + 16 * i;
        let offset = u32_at(font, at + 8) as usize;
        let length = u32_at(font, at + 12) as usize;
        let checksum = sum(&font[offset..offset + length]);
        put_u32(font, at + 4, checksum);
    }
    fix_adjustment(font);
}

/// A font of `tables`, laid out in the order given, with every derived value
/// correct.
fn build(tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let count = u16::try_from(tables.len()).unwrap();
    let entry_selector = u16::try_from(count.ilog2()).unwrap();
    let search_range = (1u16 << entry_selector) * 16;
    let mut font = vec![0, 1, 0, 0];
    for value in [
        count,
        search_range,
        entry_selector,
        count * 16 - search_range,
    ] {
        font.extend(value.to_be_bytes());
    }
    let mut offset = 12 + 16 * tables.len();
    for (tag, data) in tables {
        font.extend(*tag);
        font.extend([0; 4]);
        font.extend(u32::try_from(offset).unwrap().to_be_bytes());
        font.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in tables {
        font.extend(data);
        font.resize(font.len().next_multiple_of(4), 0);
    }
    fix_checksums(&mut font);
    font
}

fn head() -> Vec<u8> {
    let mut head = vec![0u8; 54];
    put_u32(&mut head, 0, 0x0001_0000);
    put_u32(&mut head, 12, 0x5F0F_3CF5);
    put_u16(&mut head, 18, 1000);
    head
}

/// A format 6 subtable that maps one character.
fn format6(language: u16) -> Vec<u8> {
    [6, 12, language, 0x41, 1, 1]
        .iter()
        .flat_map(|value: &u16| value.to_be_bytes())
        .collect()
}

/// A `cmap` table with one subtable for each `(platform, encoding)`.
fn cmap(records: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let count = u16::try_from(records.len()).unwrap();
    let mut table = vec![0, 0];
    table.extend(count.to_be_bytes());
    let mut offset = 4 + 8 * records.len();
    for (platform, encoding, subtable) in records {
        table.extend(platform.to_be_bytes());
        table.extend(encoding.to_be_bytes());
        table.extend(u32::try_from(offset).unwrap().to_be_bytes());
        offset += subtable.len();
    }
    for (_, _, subtable) in records {
        table.extend(subtable);
    }
    table
}

fn font_with_cmap(cmap: Vec<u8>) -> Vec<u8> {
    build(&[
        (b"aaaa", vec![1, 2, 3, 4, 5]),
        (b"cmap", cmap),
        (b"head", head()),
    ])
}

fn good_font() -> Vec<u8> {
    font_with_cmap(cmap(&[(0, 3, format6(0)), (3, 1, format6(0))]))
}

/// The ids of the rules `font` breaks.
fn failures(font: &[u8]) -> Vec<&'static str> {
    check(font)
        .unwrap()
        .into_iter()
        .filter(|result| matches!(result.outcome, Outcome::Fail(_)))
        .map(|result| result.rule.id)
        .collect()
}

fn outcome(font: &[u8], id: &str) -> Outcome {
    check(font)
        .unwrap()
        .into_iter()
        .find(|result| result.rule.id == id)
        .unwrap()
        .outcome
}

#[test]
fn a_correct_font_passes_every_rule() {
    for result in check(&good_font()).unwrap() {
        assert_eq!(result.outcome, Outcome::Pass, "{}", result.rule.id);
    }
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
    let font = build(&[(b"aaaa", vec![1]), (b"aaaa", vec![2]), (b"head", head())]);
    assert_eq!(failures(&font), ["sfnt/table-tags-unique"]);
}

#[test]
fn a_table_past_the_end_of_the_file_fails() {
    let mut font = good_font();
    let at = record(&font, b"head") + 12;
    put_u32(&mut font, at, 5000);
    assert!(failures(&font).contains(&"sfnt/table-in-file"));
}

#[test]
fn a_table_off_a_four_byte_boundary_fails() {
    let mut font = good_font();
    let at = record(&font, b"head") + 8;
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
    let mut font = build(&[(b"aaaa", vec![1, 2, 3, 4]), (b"head", head())]);
    font[28..32].copy_from_slice(b"hfad");
    assert!(matches!(
        outcome(&font, "head/checksum-adjustment"),
        Outcome::NotApplicable(_)
    ));
}

#[test]
fn encoding_records_out_of_platform_order_fail() {
    let font = font_with_cmap(cmap(&[(3, 1, format6(0)), (0, 3, format6(0))]));
    assert_eq!(failures(&font), ["cmap/encoding-records-sorted"]);
}

#[test]
fn encoding_records_out_of_language_order_fail() {
    let font = font_with_cmap(cmap(&[(1, 0, format6(2)), (1, 0, format6(1))]));
    assert_eq!(failures(&font), ["cmap/encoding-records-sorted"]);
}

#[test]
fn encoding_records_in_language_order_pass() {
    let font = font_with_cmap(cmap(&[(1, 0, format6(1)), (1, 0, format6(2))]));
    assert_eq!(failures(&font), [] as [&str; 0]);
}

#[test]
fn a_repeated_encoding_record_fails() {
    let font = font_with_cmap(cmap(&[(3, 1, format6(0)), (3, 1, format6(0))]));
    assert_eq!(failures(&font), ["cmap/encoding-records-sorted"]);
}

#[test]
fn a_cmap_that_ends_inside_its_records_is_undecided() {
    let mut table = cmap(&[(0, 3, format6(0)), (3, 1, format6(0))]);
    table.truncate(10);
    let font = font_with_cmap(table);
    assert!(matches!(
        outcome(&font, "cmap/encoding-records-sorted"),
        Outcome::Undecided(_)
    ));
}

#[test]
fn a_font_without_cmap_has_no_encoding_records_to_check() {
    let font = build(&[(b"head", head())]);
    assert!(matches!(
        outcome(&font, "cmap/encoding-records-sorted"),
        Outcome::NotApplicable(_)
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
