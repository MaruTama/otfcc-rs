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

/// A format 4 subtable that maps U+0041 to glyph 1, with the closing
/// segment.
pub fn format4(language: u16) -> Vec<u8> {
    format4_of(language, 0x41)
}

/// A format 4 subtable that maps `code` to glyph 1.
pub fn format4_of(language: u16, code: u16) -> Vec<u8> {
    let delta = 1u16.wrapping_sub(code);
    words(&[
        4, 32, language, 4, 4, 1, 0, code, 0xFFFF, 0, code, 0xFFFF, delta, 1, 0, 0,
    ])
}

/// A format 8, 12 or 13 subtable of `groups`: the first and last character
/// codes and a glyph.
pub fn grouped(format: u16, groups: &[(u32, u32, u32)]) -> Vec<u8> {
    let bitmap = if format == 8 { 8192 } else { 0 };
    let length = 16 + bitmap + 12 * groups.len();
    let mut subtable = words(&[format, 0]);
    subtable.extend(u32::try_from(length).unwrap().to_be_bytes());
    subtable.extend([0; 4]);
    subtable.resize(subtable.len() + bitmap, 0);
    subtable.extend(u32::try_from(groups.len()).unwrap().to_be_bytes());
    for (start, end, glyph) in groups {
        for value in [start, end, glyph] {
            subtable.extend(value.to_be_bytes());
        }
    }
    subtable
}

/// A format 10 subtable that maps one character.
pub fn format10() -> Vec<u8> {
    let mut subtable = words(&[10, 0]);
    for value in [22u32, 0, 0x41, 1] {
        subtable.extend(value.to_be_bytes());
    }
    subtable.extend(words(&[1]));
    subtable
}

fn u24(value: u32) -> [u8; 3] {
    let [_, a, b, c] = value.to_be_bytes();
    [a, b, c]
}

/// One variation selector of a format 14 subtable: the selector, the
/// ranges of its Default UVS table (a first value and a count of further
/// values) and the mappings of its Non-Default UVS table. An empty list
/// leaves that table out.
pub type Selector = (u32, Vec<(u32, u8)>, Vec<(u32, u16)>);

pub fn format14(selectors: &[Selector]) -> Vec<u8> {
    let mut records = Vec::new();
    let mut data = Vec::new();
    let start = 10 + 11 * selectors.len();
    for (selector, ranges, mappings) in selectors {
        records.extend(u24(*selector));
        let mut offset = |empty: bool, data: &Vec<u8>| {
            let at = if empty { 0 } else { start + data.len() };
            records.extend(u32::try_from(at).unwrap().to_be_bytes());
        };
        offset(ranges.is_empty(), &data);
        if !ranges.is_empty() {
            data.extend(u32::try_from(ranges.len()).unwrap().to_be_bytes());
            for (first, more) in ranges {
                data.extend(u24(*first));
                data.push(*more);
            }
        }
        offset(mappings.is_empty(), &data);
        if !mappings.is_empty() {
            data.extend(u32::try_from(mappings.len()).unwrap().to_be_bytes());
            for (value, glyph) in mappings {
                data.extend(u24(*value));
                data.extend(glyph.to_be_bytes());
            }
        }
    }
    let mut subtable = words(&[14]);
    subtable.extend(u32::try_from(start + data.len()).unwrap().to_be_bytes());
    subtable.extend(u32::try_from(selectors.len()).unwrap().to_be_bytes());
    subtable.extend(records);
    subtable.extend(data);
    subtable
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

/// A version 1 `name` table whose language tags are the strings `tags`.
pub fn name_tagged(records: &[Name], tags: &[Vec<u8>]) -> Vec<u8> {
    let mut table = name(1, records, Some(u16::try_from(tags.len()).unwrap()));
    let mut offset =
        u16::try_from(records.iter().map(|record| record.4.len()).sum::<usize>()).unwrap();
    for (i, tag) in tags.iter().enumerate() {
        let length = u16::try_from(tag.len()).unwrap();
        let at = 6 + 12 * records.len() + 2 + 4 * i;
        put_u16(&mut table, at, length);
        put_u16(&mut table, at + 2, offset);
        offset += length;
        table.extend(tag);
    }
    table
}

/// `text` in UTF-16BE.
pub fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_be_bytes).collect()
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
    // usLastCharIndex: what a font with supplementary characters has.
    put_u16(&mut os2, 66, 0xFFFF);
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
    // underlineThickness: the yStrikeoutSize of `os2`.
    put_u16(&mut post, 10, 50);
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
        (*b"cmap", cmap(&[(0, 3, format4(0)), (3, 1, format4(0))])),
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

/// A five-byte DICT integer, so that a DICT is as long whatever the value.
fn dict_int(value: usize) -> Vec<u8> {
    let mut operand = vec![29];
    operand.extend(u32::try_from(value).unwrap().to_be_bytes());
    operand
}

/// What only a CID-keyed font has.
pub struct CidParts {
    /// Bytes of the Top DICT before the ROS operator.
    pub before_ros: Vec<u8>,
    /// The Private DICT of each Font DICT; `None` is a Font DICT that
    /// names none.
    pub privates: Vec<Option<Vec<u8>>>,
    pub fd_select: Vec<u8>,
}

/// The parts of a `CFF ` table that tests change.
pub struct CffParts {
    pub names: Vec<Vec<u8>>,
    /// Bytes of the Top DICT, before the operators that hold offsets.
    pub top: Vec<u8>,
    pub glyphs: usize,
    /// The charset the Top DICT points to; `None` leaves the operator out.
    pub charset: Option<Vec<u8>>,
    /// The Private DICT of the Top DICT; `None` leaves the operator out.
    pub private: Option<Vec<u8>>,
    pub cid: Option<CidParts>,
}

impl CffParts {
    /// A font of two glyphs with an empty Private DICT.
    pub fn plain() -> Self {
        CffParts {
            names: vec![b"Font".to_vec()],
            top: Vec::new(),
            glyphs: 2,
            charset: None,
            private: Some(Vec::new()),
            cid: None,
        }
    }

    /// A CID-keyed font of two glyphs, with one Font DICT.
    pub fn cid() -> Self {
        CffParts {
            charset: Some(vec![2, 0, 1, 0, 0]),
            private: None,
            cid: Some(CidParts {
                before_ros: Vec::new(),
                privates: vec![Some(Vec::new())],
                fd_select: vec![3, 0, 1, 0, 0, 0, 0, 2],
            }),
            ..Self::plain()
        }
    }

    /// The table: the header, the Name, Top DICT, String and Global Subr
    /// INDEXes, the CharStrings INDEX, the charset, FDSelect, the Font DICT
    /// INDEX and the Private DICTs.
    pub fn build(&self) -> Vec<u8> {
        let names: Vec<&[u8]> = self.names.iter().map(Vec::as_slice).collect();
        let names = index(&names);
        let strings = index(&[b"one", b"two"]);
        let subrs = index(&[]);
        let charstring: &[u8] = &[14];
        let charstrings = index(&vec![charstring; self.glyphs]);
        let charset = self.charset.clone().unwrap_or_default();
        let fd_select = self.cid.as_ref().map_or(&[][..], |cid| &cid.fd_select);
        let privates: Vec<&Option<Vec<u8>>> = match &self.cid {
            Some(cid) => cid.privates.iter().collect(),
            None => vec![&self.private],
        };
        // The operator that points to each Private DICT, given where the
        // first one starts.
        let private_operators = |mut at: usize| -> Vec<Vec<u8>> {
            privates
                .iter()
                .map(|private| {
                    let Some(private) = private else {
                        return Vec::new();
                    };
                    let operator = [dict_int(private.len()), dict_int(at), vec![18]].concat();
                    at += private.len();
                    operator
                })
                .collect()
        };
        let font_dicts = |privates_at: usize| -> Vec<u8> {
            let dicts = private_operators(privates_at);
            index(&dicts.iter().map(Vec::as_slice).collect::<Vec<_>>())
        };
        // The Top DICT, given where the CharStrings INDEX starts.
        let top_dict = |charstrings_at: usize| -> Vec<u8> {
            let charset_at = charstrings_at + charstrings.len();
            let fd_select_at = charset_at + charset.len();
            let font_dicts_at = fd_select_at + fd_select.len();
            let mut dict = Vec::new();
            if let Some(cid) = &self.cid {
                dict.extend(&cid.before_ros);
                dict.extend([28, 1, 135, 28, 1, 136, 139, 12, 30]);
            }
            dict.extend(&self.top);
            if self.charset.is_some() {
                dict.extend([dict_int(charset_at), vec![15]].concat());
            }
            dict.extend([dict_int(charstrings_at), vec![17]].concat());
            if self.cid.is_some() {
                let privates_at = font_dicts_at + font_dicts(0).len();
                dict.extend([dict_int(fd_select_at), vec![12, 37]].concat());
                dict.extend([dict_int(font_dicts_at), vec![12, 36]].concat());
                debug_assert!(privates_at > 0);
            } else {
                dict.extend(private_operators(font_dicts_at).concat());
            }
            dict
        };
        let top_len = index(&[&top_dict(0)]).len();
        let charstrings_at = 4 + names.len() + top_len + strings.len() + subrs.len();
        let font_dicts_at = charstrings_at + charstrings.len() + charset.len() + fd_select.len();
        let font_dicts = match &self.cid {
            Some(_) => font_dicts(font_dicts_at + font_dicts(0).len()),
            None => Vec::new(),
        };
        let mut table = [
            vec![1, 0, 4, 1],
            names,
            index(&[&top_dict(charstrings_at)]),
            strings,
            subrs,
            charstrings,
            charset,
            fd_select.to_vec(),
            font_dicts,
        ]
        .concat();
        for private in privates.into_iter().flatten() {
            table.extend(private);
        }
        table
    }
}

/// A `CFF ` table with the Name INDEX `names`, a Top DICT that starts with
/// `top_dict`, and `glyphs` charstrings.
pub fn cff(names: &[&[u8]], top_dict: &[u8], glyphs: usize) -> Vec<u8> {
    CffParts {
        names: names.iter().map(|name| name.to_vec()).collect(),
        top: top_dict.to_vec(),
        glyphs,
        ..CffParts::plain()
    }
    .build()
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

/// A point of a simple glyph: x, y and whether it is on the curve.
pub type Point = (i16, i16, bool);

/// A simple glyph of `contours`, each a list of points: x, y and whether
/// the point is on the curve. Every coordinate is stored in two bytes.
pub fn simple(contours: &[&[Point]]) -> Vec<u8> {
    let points: Vec<Point> = contours.concat();
    let bound = |pick: fn(&Point) -> i16, max: bool| {
        let values = points.iter().map(pick);
        if max { values.max() } else { values.min() }.unwrap_or(0)
    };
    let mut glyph = Vec::new();
    for value in [
        i16::try_from(contours.len()).unwrap(),
        bound(|point| point.0, false),
        bound(|point| point.1, false),
        bound(|point| point.0, true),
        bound(|point| point.1, true),
    ] {
        glyph.extend(value.to_be_bytes());
    }
    let mut end = 0;
    for contour in contours {
        end += contour.len();
        glyph.extend(u16::try_from(end - 1).unwrap().to_be_bytes());
    }
    glyph.extend([0, 0]);
    glyph.extend(points.iter().map(|point| u8::from(point.2)));
    let picks: [fn(&Point) -> i16; 2] = [|point| point.0, |point| point.1];
    for pick in picks {
        let mut previous = 0;
        for point in &points {
            glyph.extend((pick(point) - previous).to_be_bytes());
            previous = pick(point);
        }
    }
    glyph
}

/// A composite glyph of `components`, each the flags and a glyph. The
/// flag for more components is set on all but the last, and each record
/// has the arguments and the transformation its flags call for, all 0.
pub fn composite(components: &[(u16, u16)]) -> Vec<u8> {
    let mut glyph = vec![0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0];
    for (i, (flags, component)) in components.iter().enumerate() {
        let more = if i + 1 < components.len() { 0x20 } else { 0 };
        glyph.extend(words(&[flags | more, *component]));
        let arguments = if flags & 1 != 0 { 4 } else { 2 };
        let transform = if flags & 0x8 != 0 {
            2
        } else if flags & 0x40 != 0 {
            4
        } else if flags & 0x80 != 0 {
            8
        } else {
            0
        };
        glyph.resize(glyph.len() + arguments + transform, 0);
    }
    glyph
}

/// The word at `at` of `glyph`, or 0 past its end.
fn word(glyph: &[u8], at: usize) -> u16 {
    glyph.get(at..at + 2).map_or(0, |bytes| u16_at(bytes, 0))
}

/// The glyphs the components of the composite `glyph` name.
fn components_of(glyph: &[u8]) -> Vec<usize> {
    let mut components = Vec::new();
    let mut at = 10;
    while at + 4 <= glyph.len() {
        let flags = word(glyph, at);
        components.push(usize::from(word(glyph, at + 2)));
        let arguments = if flags & 1 != 0 { 4 } else { 2 };
        let transform = if flags & 0x8 != 0 {
            2
        } else if flags & 0x40 != 0 {
            4
        } else if flags & 0x80 != 0 {
            8
        } else {
            0
        };
        at += 4 + arguments + transform;
        if flags & 0x20 == 0 {
            break;
        }
    }
    components
}

/// The points and the contours of the glyph `id` with its components in
/// place, followed `depth` levels down.
fn outline(glyphs: &[Vec<u8>], id: usize, depth: u8) -> (u16, u16) {
    let Some(glyph) = glyphs.get(id).filter(|glyph| glyph.len() >= 10) else {
        return (0, 0);
    };
    match word(glyph, 0).cast_signed() {
        0 => (0, 0),
        contours @ 1.. => {
            let contours = contours.cast_unsigned();
            let last = word(glyph, 8 + 2 * usize::from(contours));
            (last.wrapping_add(1), contours)
        }
        _ if depth == 0 => (0, 0),
        _ => components_of(glyph)
            .into_iter()
            .map(|component| outline(glyphs, component, depth - 1))
            .fold((0, 0), |sum, part| (sum.0 + part.0, sum.1 + part.1)),
    }
}

/// Sets the fields of `maxp` that follow from `glyphs`, other than
/// `maxComponentDepth`.
fn profile(maxp: &mut [u8], glyphs: &[Vec<u8>]) {
    let mut fields = [0u16; 6];
    for (id, glyph) in glyphs.iter().enumerate() {
        let (points, contours) = outline(glyphs, id, 8);
        let composite = word(glyph, 0).cast_signed() < 0;
        let found = if composite {
            let elements = u16::try_from(components_of(glyph).len()).unwrap();
            [0, 0, points, contours, 0, elements]
        } else {
            let instructions = word(glyph, 10 + 2 * usize::from(contours));
            [points, contours, 0, 0, instructions, 0]
        };
        for (field, value) in fields.iter_mut().zip(found) {
            *field = (*field).max(value);
        }
    }
    for (at, value) in [6, 8, 10, 12, 26, 28].into_iter().zip(fields) {
        put_u16(maxp, at, value);
    }
}

/// Adds a version 1.1 `vhea` table of two long metrics, and `vmtx`.
pub fn add_vertical(tables: &mut Tables, vmtx: Vec<u8>) {
    let mut vhea = vec![0u8; 36];
    put_u32(&mut vhea, 0, 0x0001_1000);
    put_u16(&mut vhea, 34, 2);
    tables.extend([(*b"vhea", vhea), (*b"vmtx", vmtx)]);
}

/// The tables of a TrueType font of `glyphs`, with `depth` as the
/// `maxComponentDepth` of `maxp`.
pub fn truetype_of(glyphs: &[Vec<u8>], depth: u16) -> Tables {
    let count = u16::try_from(glyphs.len()).unwrap();
    let mut tables = truetype();
    let mut glyf = Vec::new();
    let mut loca = vec![0u16];
    for glyph in glyphs {
        glyf.extend(glyph);
        glyf.resize(glyf.len().next_multiple_of(2), 0);
        loca.push(u16::try_from(glyf.len() / 2).unwrap());
    }
    *table(&mut tables, b"glyf") = glyf;
    *table(&mut tables, b"loca") = words(&loca);
    let maxp = table(&mut tables, b"maxp");
    put_u16(maxp, 4, count);
    put_u16(maxp, 30, depth);
    profile(maxp, glyphs);
    *table(&mut tables, b"hmtx") = vec![0; 4 + 2 * usize::from(count)];
    // The bounding box of the glyphs with contours, and what it gives
    // 'hhea' when every advance width and left side bearing is 0.
    let bounds: Vec<[i16; 4]> = glyphs
        .iter()
        .filter(|glyph| glyph.len() >= 10 && u16_at(glyph, 0) != 0)
        .map(|glyph| [2, 4, 6, 8].map(|at| u16_at(glyph, at).cast_signed()))
        .collect();
    if !bounds.is_empty() {
        let pick = |at: usize, max: bool| {
            let values = bounds.iter().map(|bound| bound[at]);
            if max { values.max() } else { values.min() }.unwrap()
        };
        let head = table(&mut tables, b"head");
        for (at, value) in [pick(0, false), pick(1, false), pick(2, true), pick(3, true)]
            .into_iter()
            .enumerate()
        {
            put_u16(head, 36 + 2 * at, value.cast_unsigned());
        }
        let widths = bounds.iter().map(|bound| bound[2] - bound[0]);
        let widest = widths.clone().max().unwrap();
        let hhea = table(&mut tables, b"hhea");
        put_u16(hhea, 14, (-widest).cast_unsigned());
        put_u16(hhea, 16, widest.cast_unsigned());
    }
    tables
}
