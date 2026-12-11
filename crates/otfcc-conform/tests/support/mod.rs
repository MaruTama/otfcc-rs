//! Builds small fonts that keep every rule, for tests to break in one place.
#![allow(clippy::unwrap_used, dead_code)]

use otfcc_conform::{Outcome, check};

pub type Tables = Vec<([u8; 4], Vec<u8>)>;

pub fn u16_at(data: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([data[at], data[at + 1]])
}

pub fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

pub fn put_u16(data: &mut [u8], at: usize, value: u16) {
    data[at..at + 2].copy_from_slice(&value.to_be_bytes());
}

pub fn put_u32(data: &mut [u8], at: usize, value: u32) {
    data[at..at + 4].copy_from_slice(&value.to_be_bytes());
}

pub fn words(values: &[u16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_be_bytes())
        .collect()
}

fn sum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, chunk| {
        let mut word = [0u8; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// Where the record of `tag` starts in the table directory.
pub fn record(font: &[u8], tag: &[u8; 4]) -> usize {
    (0..usize::from(u16_at(font, 4)))
        .map(|i| 12 + 16 * i)
        .find(|&at| &font[at..at + 4] == tag)
        .unwrap()
}

pub fn table_offset(font: &[u8], tag: &[u8; 4]) -> usize {
    u32_at(font, record(font, tag) + 8) as usize
}

/// Sets `checksumAdjustment` to the value the rest of the file calls for.
pub fn fix_adjustment(font: &mut [u8]) {
    let at = table_offset(font, b"head") + 8;
    put_u32(font, at, 0);
    let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(sum(font));
    put_u32(font, at, adjustment);
}

/// Sets every table record's checksum, then `checksumAdjustment`.
pub fn fix_checksums(font: &mut [u8]) {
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

/// A font of `tables`, sorted by tag, with every derived value correct.
pub fn build(version: &[u8; 4], mut tables: Tables) -> Vec<u8> {
    tables.sort_by_key(|(tag, _)| *tag);
    let count = u16::try_from(tables.len()).unwrap();
    let entry_selector = u16::try_from(count.ilog2()).unwrap();
    let search_range = (1u16 << entry_selector) * 16;
    let mut font = version.to_vec();
    font.extend(words(&[
        count,
        search_range,
        entry_selector,
        count * 16 - search_range,
    ]));
    let mut offset = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        font.extend(tag);
        font.extend([0; 4]);
        font.extend(u32::try_from(offset).unwrap().to_be_bytes());
        font.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        font.extend(data);
        font.resize(font.len().next_multiple_of(4), 0);
    }
    fix_checksums(&mut font);
    font
}

/// The table `tag` of `tables`, to change.
pub fn table<'a>(tables: &'a mut Tables, tag: &[u8; 4]) -> &'a mut Vec<u8> {
    &mut tables.iter_mut().find(|(t, _)| t == tag).unwrap().1
}

pub fn remove(tables: &mut Tables, tag: &[u8; 4]) {
    tables.retain(|(t, _)| t != tag);
}

/// A format 6 subtable that maps one character.
pub fn format6(language: u16) -> Vec<u8> {
    words(&[6, 12, language, 0x41, 1, 1])
}

/// A `cmap` table with one subtable for each `(platform, encoding)`.
pub fn cmap(records: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut table = words(&[0, u16::try_from(records.len()).unwrap()]);
    let mut offset = 4 + 8 * records.len();
    for (platform, encoding, subtable) in records {
        table.extend(words(&[*platform, *encoding]));
        table.extend(u32::try_from(offset).unwrap().to_be_bytes());
        offset += subtable.len();
    }
    for (_, _, subtable) in records {
        table.extend(subtable);
    }
    table
}

/// One record of a `name` table: platform, encoding, language, name ID and
/// the string.
pub type Name = (u16, u16, u16, u16, Vec<u8>);

/// A `name` table. `language_tags` makes it version 1.
pub fn name(version: u16, records: &[Name], language_tags: Option<u16>) -> Vec<u8> {
    let count = u16::try_from(records.len()).unwrap();
    let header = 6 + 12 * records.len() + language_tags.map_or(0, |tags| 2 + 4 * usize::from(tags));
    let mut table = words(&[version, count, u16::try_from(header).unwrap()]);
    let mut offset = 0u16;
    for (platform, encoding, language, id, string) in records {
        let length = u16::try_from(string.len()).unwrap();
        table.extend(words(&[
            *platform, *encoding, *language, *id, length, offset,
        ]));
        offset += length;
    }
    if let Some(tags) = language_tags {
        table.extend(words(&[tags]));
        for _ in 0..tags {
            table.extend(words(&[0, 0]));
        }
    }
    for (.., string) in records {
        table.extend(string);
    }
    table
}

pub fn good_names() -> Vec<Name> {
    vec![
        (0, 3, 0, 1, words(&[0x41])),
        (3, 1, 0x409, 1, words(&[0x41])),
    ]
}

fn head() -> Vec<u8> {
    let mut head = vec![0u8; 54];
    put_u16(&mut head, 0, 1);
    put_u32(&mut head, 12, 0x5F0F_3CF5);
    put_u16(&mut head, 18, 1000);
    put_u16(&mut head, 48, 2);
    head
}

fn hhea() -> Vec<u8> {
    let mut hhea = vec![0u8; 36];
    put_u16(&mut hhea, 0, 1);
    put_u16(&mut hhea, 34, 2);
    hhea
}

/// A version 0 `OS/2` table.
fn os2() -> Vec<u8> {
    let mut os2 = vec![0u8; 78];
    put_u16(&mut os2, 4, 400);
    put_u16(&mut os2, 6, 5);
    for size in [10, 12, 18, 20, 26] {
        put_u16(&mut os2, size, 50);
    }
    put_u16(&mut os2, 62, 0x40);
    os2
}

/// Makes `os2` a table of `version`, as long as that version is.
pub fn set_os2_version(os2: &mut Vec<u8>, version: u16) {
    put_u16(os2, 0, version);
    os2.resize([78, 86, 96, 96, 96, 100][usize::from(version)], 0);
    if version == 5 {
        put_u16(os2, 98, 0xFFFF);
    }
}

fn post(version: u32) -> Vec<u8> {
    let mut post = vec![0u8; 32];
    put_u32(&mut post, 0, version);
    post
}

/// A version 2.0 `post` table for `num_glyphs` glyphs, all named by `names`.
pub fn post2(num_glyphs: u16, names: &[&[u8]]) -> Vec<u8> {
    let mut table = post(0x0002_0000);
    table.extend(words(&[num_glyphs]));
    for glyph in 0..num_glyphs {
        table.extend(words(&[258 + glyph % u16::try_from(names.len()).unwrap()]));
    }
    for name in names {
        table.push(u8::try_from(name.len()).unwrap());
        table.extend(*name);
    }
    table
}

/// The tables every font has, for a font of two glyphs.
fn common() -> Tables {
    vec![
        (*b"OS/2", os2()),
        (*b"aaaa", vec![1, 2, 3, 4, 5]),
        (*b"cmap", cmap(&[(0, 3, format6(0)), (3, 1, format6(0))])),
        (*b"head", head()),
        (*b"hhea", hhea()),
        (*b"hmtx", vec![0; 8]),
        (*b"name", name(0, &good_names(), None)),
        (*b"post", post(0x0003_0000)),
    ]
}

/// The tables of a font with TrueType outlines that keeps every rule. Its
/// first glyph is a header with no contours, and its second is empty.
pub fn truetype() -> Tables {
    let mut maxp = vec![0u8; 32];
    put_u32(&mut maxp, 0, 0x0001_0000);
    put_u16(&mut maxp, 4, 2);
    let mut tables = common();
    tables.extend([
        (*b"glyf", vec![0; 12]),
        (*b"loca", words(&[0, 6, 6])),
        (*b"maxp", maxp),
    ]);
    tables
}

/// A CFF INDEX of `objects`, with one-byte offsets.
pub fn index(objects: &[&[u8]]) -> Vec<u8> {
    let mut index = words(&[u16::try_from(objects.len()).unwrap()]);
    if objects.is_empty() {
        return index;
    }
    index.push(1);
    let mut offset = 1u8;
    index.push(offset);
    for object in objects {
        offset += u8::try_from(object.len()).unwrap();
        index.push(offset);
    }
    index.extend(objects.concat());
    index
}

/// A `CFF ` table: the header, the Name INDEX `names`, a Top DICT that
/// holds `top_dict` and then the CharStrings operator, the String and
/// Global Subr INDEXes, and a CharStrings INDEX of `glyphs` charstrings.
pub fn cff(names: &[&[u8]], top_dict: &[u8], glyphs: usize) -> Vec<u8> {
    let names = index(names);
    let strings = index(&[b"one", b"two"]);
    let subrs = index(&[]);
    let top_len = top_dict.len() + 6;
    let charstrings = 4 + names.len() + 5 + top_len + strings.len() + subrs.len();
    let mut dict = top_dict.to_vec();
    dict.push(29);
    dict.extend(u32::try_from(charstrings).unwrap().to_be_bytes());
    dict.push(17);
    let charstring: &[u8] = &[14];
    [
        vec![1, 0, 4, 1],
        names,
        index(&[&dict]),
        strings,
        subrs,
        index(&vec![charstring; glyphs]),
    ]
    .concat()
}

pub fn good_cff() -> Vec<u8> {
    cff(&[b"Font"], &[], 2)
}

/// The tables of a font with CFF outlines that keeps every rule.
pub fn opentype_cff() -> Tables {
    let mut tables = common();
    tables.extend([
        (*b"CFF ", good_cff()),
        (*b"maxp", vec![0, 0, 0x50, 0, 0, 2]),
    ]);
    tables
}

pub fn truetype_font(tables: Tables) -> Vec<u8> {
    build(&[0, 1, 0, 0], tables)
}

pub fn cff_font(tables: Tables) -> Vec<u8> {
    build(b"OTTO", tables)
}

/// The ids of the rules `font` breaks.
pub fn failures(font: &[u8]) -> Vec<&'static str> {
    check(font)
        .unwrap()
        .into_iter()
        .filter(|result| matches!(result.outcome, Outcome::Fail(_)))
        .map(|result| result.rule.id)
        .collect()
}

pub fn outcome(font: &[u8], id: &str) -> Outcome {
    check(font)
        .unwrap()
        .into_iter()
        .find(|result| result.rule.id == id)
        .unwrap()
        .outcome
}

/// The only rule the font of `tables` breaks, after `change`.
pub fn truetype_breaks(tag: &[u8; 4], change: impl FnOnce(&mut Vec<u8>)) -> Vec<&'static str> {
    let mut tables = truetype();
    change(table(&mut tables, tag));
    failures(&truetype_font(tables))
}

pub fn cff_breaks(tag: &[u8; 4], change: impl FnOnce(&mut Vec<u8>)) -> Vec<&'static str> {
    let mut tables = opentype_cff();
    change(table(&mut tables, tag));
    failures(&cff_font(tables))
}
