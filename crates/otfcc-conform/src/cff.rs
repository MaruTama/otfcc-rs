//! The `CFF ` table as far as its header, the four INDEXes behind it and
//! the DICTs.
use crate::Outcome;
use crate::sfnt::Sfnt;
use otfcc_binary::{FontReader, ReadError};
use std::collections::HashMap;

/// The INDEXes that follow the header, in the order of the technical note's
/// Table 1.
const LEADING_INDEXES: [&str; 4] = ["Name", "Top DICT", "String", "Global Subr"];

/// A DICT operator: one byte, or the escape byte 12 and a second one.
pub(crate) type Operator = (u8, Option<u8>);

pub(crate) const CHARSTRING_TYPE: Operator = (12, Some(6));
pub(crate) const CHARSTRINGS: Operator = (17, None);
pub(crate) const CHARSET: Operator = (15, None);
pub(crate) const PRIVATE: Operator = (18, None);
pub(crate) const SYNTHETIC_BASE: Operator = (12, Some(20));
pub(crate) const ROS: Operator = (12, Some(30));
pub(crate) const ENCODING: Operator = (16, None);
pub(crate) const FD_ARRAY: Operator = (12, Some(36));
pub(crate) const FD_SELECT: Operator = (12, Some(37));

/// An operator of a DICT and its operands. An operand that is a real
/// number is `None`.
pub(crate) type Entry = (Operator, Vec<Option<i32>>);

/// Why a DICT could not be read.
pub(crate) enum DictError {
    /// It ends inside an operand or an operator.
    Truncated,
    /// It holds this byte, which Table 3 reserves.
    Reserved(u8),
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum DictKind {
    Top,
    Font,
    Private,
}

/// A DICT of the font and what to call it.
pub(crate) struct Dict<'a> {
    pub kind: DictKind,
    pub name: String,
    pub bytes: &'a [u8],
}

/// The operands of `operator` among `entries`.
pub(crate) fn operands(entries: &[Entry], operator: Operator) -> Option<&[Option<i32>]> {
    entries
        .iter()
        .rev()
        .find(|(found, _)| *found == operator)
        .map(|(_, operands)| operands.as_slice())
}

#[derive(Debug)]
pub(crate) struct Index {
    pub name: &'static str,
    pub count: u16,
    /// The `offSize` field. An empty INDEX has none.
    pub off_size: Option<u8>,
    /// The offset array. Empty when `off_size` is not a size offsets can
    /// have.
    pub offsets: Vec<u32>,
    /// Where the byte before the object data is in the table.
    data: usize,
}

#[derive(Debug)]
pub(crate) struct Cff<'a> {
    table: &'a [u8],
    /// The header's `offSize` field.
    pub off_size: u8,
    /// The leading INDEXes, as many as could be found.
    pub indexes: Vec<Index>,
    /// Why the INDEXes after the last one in `indexes` could not be found.
    pub stopped: Option<String>,
}

impl<'a> Cff<'a> {
    /// The `CFF ` table of `font`, or the outcome of every rule about it
    /// when there is no such table or no header in it.
    pub fn of(font: &Sfnt<'a>) -> Result<Self, Outcome> {
        let table = font.need(b"CFF ", 0)?;
        Self::parse(table)
            .map_err(|_| Outcome::Undecided("'CFF ' ends inside its header".to_owned()))
    }

    fn parse(table: &'a [u8]) -> Result<Self, ReadError> {
        let mut r = FontReader::new(table);
        r.skip(2)?;
        let hdr_size = r.u8()?;
        let off_size = r.u8()?;
        let mut cff = Cff {
            table,
            off_size,
            indexes: Vec::new(),
            stopped: None,
        };
        let mut r = r.at(usize::from(hdr_size))?;
        for name in LEADING_INDEXES {
            match read_index(&mut r, name) {
                Ok((index, None)) => cff.indexes.push(index),
                Ok((index, Some(why))) => {
                    cff.indexes.push(index);
                    cff.stopped = Some(why);
                    break;
                }
                Err(_) => {
                    cff.stopped = Some(format!("'CFF ' ends inside the {name} INDEX"));
                    break;
                }
            }
        }
        Ok(cff)
    }

    /// What a rule about every INDEX returns: `failures`, or, when it found
    /// none but some INDEX was never reached, that it could not decide.
    pub fn checked(&self, failures: Vec<String>) -> Result<Vec<String>, Outcome> {
        match &self.stopped {
            Some(why) if failures.is_empty() => Err(Outcome::Undecided(why.clone())),
            _ => Ok(failures),
        }
    }

    /// The objects of `index`, as far as the table holds them.
    pub fn objects(&self, index: &Index) -> Vec<&'a [u8]> {
        let at = |offset: u32| index.data.checked_add(usize::try_from(offset).ok()?);
        index
            .offsets
            .windows(2)
            .filter_map(|pair| self.table.get(at(pair[0])?..at(pair[1])?))
            .collect()
    }

    /// The bytes of the font's Top DICT.
    pub fn top_dict_bytes(&self) -> Result<&'a [u8], Outcome> {
        let undecided = |why: &str| Outcome::Undecided(why.to_owned());
        let index = self
            .indexes
            .get(1)
            .filter(|index| index.offsets.len() >= 2)
            .ok_or_else(|| match &self.stopped {
                Some(why) => Outcome::Undecided(why.clone()),
                None => undecided("the Top DICT INDEX is empty"),
            })?;
        let bounds = |offset: u32| index.data.checked_add(usize::try_from(offset).ok()?);
        bounds(index.offsets[0])
            .zip(bounds(index.offsets[1]))
            .and_then(|(start, end)| self.table.get(start..end))
            .ok_or_else(|| undecided("the Top DICT lies outside 'CFF '"))
    }

    /// The operators of the font's Top DICT, in the order it has them.
    pub fn top_entries(&self) -> Result<Vec<Entry>, Outcome> {
        read_dict(self.top_dict_bytes()?).map_err(|error| {
            Outcome::Undecided(
                match error {
                    DictError::Truncated => "the Top DICT ends inside an operand or an operator",
                    DictError::Reserved(_) => "the Top DICT has a reserved byte",
                }
                .to_owned(),
            )
        })
    }

    /// The integer operands of each operator of the font's Top DICT.
    pub fn top_dict(&self) -> Result<HashMap<Operator, Vec<Option<i32>>>, Outcome> {
        Ok(self.top_entries()?.into_iter().collect())
    }

    /// A reader at `offset` from the start of the table.
    pub fn reader_at(&self, offset: i32) -> Option<FontReader<'a>> {
        FontReader::new(self.table)
            .at(usize::try_from(offset).ok()?)
            .ok()
    }

    /// The objects of the INDEX at `offset` from the start of the table.
    pub fn objects_at(&self, offset: i32) -> Option<Vec<&'a [u8]>> {
        let mut r = self.reader_at(offset)?;
        match read_index(&mut r, "") {
            Ok((index, None)) => Some(self.objects(&index)),
            _ => None,
        }
    }

    /// The Private DICT that `entries` name, if they name one the table
    /// holds.
    fn private_dict(&self, entries: &[Entry], owner: &str) -> Option<Dict<'a>> {
        let &[Some(size), Some(offset)] = operands(entries, PRIVATE)? else {
            return None;
        };
        let start = usize::try_from(offset).ok()?;
        let end = start.checked_add(usize::try_from(size).ok()?)?;
        Some(Dict {
            kind: DictKind::Private,
            name: format!("the Private DICT of {owner}"),
            bytes: self.table.get(start..end)?,
        })
    }

    /// The Font DICTs of a CID-keyed font: `None` when the Top DICT names
    /// no Font DICT INDEX, or one the table does not hold.
    pub fn font_dicts(&self, top: &[Entry]) -> Option<Vec<&'a [u8]>> {
        let &[Some(offset)] = operands(top, FD_ARRAY)? else {
            return None;
        };
        self.objects_at(offset)
    }

    /// The Top DICT and every DICT that can be reached from it.
    pub fn dicts(&self) -> Result<Vec<Dict<'a>>, Outcome> {
        let top = self.top_dict_bytes()?;
        let mut dicts = vec![Dict {
            kind: DictKind::Top,
            name: "the Top DICT".to_owned(),
            bytes: top,
        }];
        let Ok(entries) = read_dict(top) else {
            return Ok(dicts);
        };
        dicts.extend(self.private_dict(&entries, "the Top DICT"));
        for (i, bytes) in self.font_dicts(&entries).into_iter().flatten().enumerate() {
            let name = format!("Font DICT {i}");
            if let Ok(entries) = read_dict(bytes) {
                dicts.extend(self.private_dict(&entries, &name));
            }
            dicts.push(Dict {
                kind: DictKind::Font,
                name,
                bytes,
            });
        }
        Ok(dicts)
    }

    /// The `count` field of the INDEX at `offset` from the start of the
    /// table.
    pub fn index_count_at(&self, offset: i32) -> Option<u16> {
        self.reader_at(offset)?.u16().ok()
    }
}

/// Reads the INDEX at `r` and leaves `r` behind its object data. The second
/// value says why the reader could not be moved there.
fn read_index(
    r: &mut FontReader<'_>,
    name: &'static str,
) -> Result<(Index, Option<String>), ReadError> {
    let count = r.u16()?;
    let mut index = Index {
        name,
        count,
        off_size: None,
        offsets: Vec::new(),
        data: 0,
    };
    if count == 0 {
        return Ok((index, None));
    }
    let off_size = r.u8()?;
    index.off_size = Some(off_size);
    if !(1..=4).contains(&off_size) {
        let why = format!("the {name} INDEX has offsets of {off_size} bytes");
        return Ok((index, Some(why)));
    }
    for _ in 0..=count {
        let mut offset = 0u32;
        for _ in 0..off_size {
            offset = offset << 8 | u32::from(r.u8()?);
        }
        index.offsets.push(offset);
    }
    // Offsets count from the byte before the object data.
    index.data = r.pos() - 1;
    let end = index.offsets.last().and_then(|&last| {
        index
            .data
            .checked_add(usize::try_from(last).ok()?)
            .filter(|&end| end >= r.pos() && end <= r.len())
    });
    let Some(end) = end else {
        let why = format!("the {name} INDEX's last offset points outside 'CFF '");
        return Ok((index, Some(why)));
    };
    *r = r.at(end)?;
    Ok((index, None))
}

/// Reads a DICT by the technical note's Table 3: operands, then the
/// operator they belong to.
pub(crate) fn read_dict(dict: &[u8]) -> Result<Vec<Entry>, DictError> {
    read(dict, &mut false)
}

/// Whether a real number of a DICT has the nibble 0xd, which Table 5
/// reserves.
pub(crate) fn has_reserved_nibble(dict: &[u8]) -> bool {
    let mut found = false;
    let _ = read(dict, &mut found);
    found
}

fn read(dict: &[u8], reserved_nibble: &mut bool) -> Result<Vec<Entry>, DictError> {
    let mut r = FontReader::new(dict);
    let mut entries = Vec::new();
    let mut operands = Vec::new();
    while r.remaining() > 0 {
        let mut byte = || r.u8().map_err(|_| DictError::Truncated);
        let b0 = byte()?;
        match b0 {
            0..=21 => {
                let second = if b0 == 12 { Some(byte()?) } else { None };
                entries.push(((b0, second), std::mem::take(&mut operands)));
            }
            28 => {
                let value = i16::from_be_bytes([byte()?, byte()?]);
                operands.push(Some(i32::from(value)));
            }
            29 => {
                let value = i32::from_be_bytes([byte()?, byte()?, byte()?, byte()?]);
                operands.push(Some(value));
            }
            30 => {
                // A real number: nibbles up to an 0xf.
                loop {
                    let pair = byte()?;
                    let (high, low) = (pair >> 4, pair & 0xF);
                    *reserved_nibble |= high == 0xD || (high != 0xF && low == 0xD);
                    if high == 0xF || low == 0xF {
                        break;
                    }
                }
                operands.push(None);
            }
            32..=246 => operands.push(Some(i32::from(b0) - 139)),
            247..=250 => {
                let value = (i32::from(b0) - 247) * 256 + i32::from(byte()?) + 108;
                operands.push(Some(value));
            }
            251..=254 => {
                let value = -(i32::from(b0) - 251) * 256 - i32::from(byte()?) - 108;
                operands.push(Some(value));
            }
            22..=27 | 31 | 255 => return Err(DictError::Reserved(b0)),
        }
    }
    Ok(entries)
}
