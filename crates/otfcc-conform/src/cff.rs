//! The `CFF ` table as far as its header and the four INDEXes behind it.
use crate::Outcome;
use crate::sfnt::Sfnt;
use otfcc_binary::{FontReader, ReadError};

/// The INDEXes that follow the header, in the order of the technical note's
/// Table 1.
const LEADING_INDEXES: [&str; 4] = ["Name", "Top DICT", "String", "Global Subr"];

#[derive(Debug)]
pub(crate) struct Index {
    pub name: &'static str,
    pub count: u16,
    /// The `offSize` field. An empty INDEX has none.
    pub off_size: Option<u8>,
    /// The offset array. Empty when `off_size` is not a size offsets can
    /// have.
    pub offsets: Vec<u32>,
}

#[derive(Debug)]
pub(crate) struct Cff {
    /// The header's `offSize` field.
    pub off_size: u8,
    /// The leading INDEXes, as many as could be found.
    pub indexes: Vec<Index>,
    /// Why the INDEXes after the last one in `indexes` could not be found.
    pub stopped: Option<String>,
}

impl Cff {
    /// The `CFF ` table of `font`, or the outcome of every rule about it
    /// when there is no such table or no header in it.
    pub fn of(font: &Sfnt<'_>) -> Result<Self, Outcome> {
        let Some(record) = font.record(b"CFF ") else {
            return Err(Outcome::NotApplicable("the font has no 'CFF ' table"));
        };
        let Some(table) = font.table(record) else {
            return Err(Outcome::Undecided(
                "the file does not hold all of 'CFF '".to_owned(),
            ));
        };
        Self::parse(table)
            .map_err(|_| Outcome::Undecided("'CFF ' ends inside its header".to_owned()))
    }

    fn parse(table: &[u8]) -> Result<Self, ReadError> {
        let mut r = FontReader::new(table);
        r.skip(2)?;
        let hdr_size = r.u8()?;
        let off_size = r.u8()?;
        let mut cff = Cff {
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

    /// `failures` as an outcome: a rule that found nothing wrong has still
    /// not passed when some INDEX was never reached.
    pub fn outcome(&self, failures: Vec<String>) -> Outcome {
        match (&self.stopped, failures.is_empty()) {
            (_, false) => Outcome::Fail(failures),
            (Some(why), true) => Outcome::Undecided(why.clone()),
            (None, true) => Outcome::Pass,
        }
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
    let end = index.offsets.last().and_then(|&last| {
        (r.pos() - 1)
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
