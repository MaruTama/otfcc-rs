//! The sfnt container: the table directory and the bytes of each table.
use crate::Outcome;
use otfcc_binary::FontReader;
use std::fmt;

/// Why a file has no table directory to check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerError {
    /// A font collection or a WOFF file, named by its four-byte signature.
    Unsupported(&'static str),
    /// The file ends inside its table directory.
    Truncated,
}

impl fmt::Display for ContainerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(kind) => write!(f, "{kind} files are not supported"),
            Self::Truncated => write!(f, "the file ends inside its table directory"),
        }
    }
}

impl std::error::Error for ContainerError {}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TableRecord {
    pub tag: [u8; 4],
    pub checksum: u32,
    pub offset: u32,
    pub length: u32,
}

impl TableRecord {
    /// The tag as text, with bytes outside printable ASCII escaped.
    pub fn name(&self) -> String {
        self.tag.escape_ascii().to_string()
    }
}

#[derive(Debug)]
pub(crate) struct Sfnt<'a> {
    pub data: &'a [u8],
    pub version: u32,
    pub search_range: u16,
    pub entry_selector: u16,
    pub range_shift: u16,
    pub records: Vec<TableRecord>,
}

impl<'a> Sfnt<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, ContainerError> {
        let mut r = FontReader::new(data);
        let truncated = |_| ContainerError::Truncated;
        let version = r.u32().map_err(truncated)?;
        match &version.to_be_bytes() {
            b"ttcf" => return Err(ContainerError::Unsupported("font collection")),
            b"wOFF" => return Err(ContainerError::Unsupported("WOFF")),
            b"wOF2" => return Err(ContainerError::Unsupported("WOFF2")),
            _ => {}
        }
        let num_tables = r.u16().map_err(truncated)?;
        let search_range = r.u16().map_err(truncated)?;
        let entry_selector = r.u16().map_err(truncated)?;
        let range_shift = r.u16().map_err(truncated)?;
        let mut records = Vec::with_capacity(usize::from(num_tables));
        for _ in 0..num_tables {
            let tag = r.bytes(4).map_err(truncated)?;
            records.push(TableRecord {
                tag: [tag[0], tag[1], tag[2], tag[3]],
                checksum: r.u32().map_err(truncated)?,
                offset: r.u32().map_err(truncated)?,
                length: r.u32().map_err(truncated)?,
            });
        }
        Ok(Sfnt {
            data,
            version,
            search_range,
            entry_selector,
            range_shift,
            records,
        })
    }

    /// The bytes of `record`'s table, if the file holds all of them.
    pub fn table(&self, record: &TableRecord) -> Option<&'a [u8]> {
        let start = usize::try_from(record.offset).ok()?;
        let end = start.checked_add(usize::try_from(record.length).ok()?)?;
        self.data.get(start..end)
    }

    /// The table `tag`, when it holds at least `len` bytes. Otherwise the
    /// outcome of a rule that reads that much of it.
    pub fn need(&self, tag: &[u8; 4], len: usize) -> Result<&'a [u8], Outcome> {
        let name = tag.escape_ascii();
        let Some(record) = self.record(tag) else {
            return Err(Outcome::NotApplicable(format!(
                "the font has no '{name}' table"
            )));
        };
        match self.table(record) {
            Some(table) if table.len() >= len => Ok(table),
            Some(table) => Err(Outcome::Undecided(format!(
                "'{name}' is {} bytes; the rule reads {len}",
                table.len()
            ))),
            None => Err(Outcome::Undecided(format!(
                "the file does not hold all of '{name}'"
            ))),
        }
    }

    pub fn has(&self, tag: &[u8; 4]) -> bool {
        self.record(tag).is_some()
    }

    /// `numGlyphs` of the `maxp` table.
    pub fn num_glyphs(&self) -> Result<u16, Outcome> {
        Ok(u16_at(self.need(b"maxp", 6)?, 4))
    }

    /// The first record with `tag`.
    pub fn record(&self, tag: &[u8; 4]) -> Option<&TableRecord> {
        self.records.iter().find(|record| &record.tag == tag)
    }
}

/// The sum of `data` as big-endian `uint32` units, the last one padded with
/// zeros (the specification's `CalcTableChecksum`).
pub(crate) fn checksum(data: &[u8]) -> u32 {
    let mut words = data.chunks_exact(4);
    let mut sum = words.by_ref().fold(0u32, |sum, word| {
        sum.wrapping_add(u32::from_be_bytes([word[0], word[1], word[2], word[3]]))
    });
    let rest = words.remainder();
    if !rest.is_empty() {
        let mut last = [0u8; 4];
        last[..rest.len()].copy_from_slice(rest);
        sum = sum.wrapping_add(u32::from_be_bytes(last));
    }
    sum
}

/// The `uint16` at `at`. The caller has asked [`Sfnt::need`] for that much.
pub(crate) fn u16_at(table: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([table[at], table[at + 1]])
}

/// The `uint32` at `at`. The caller has asked [`Sfnt::need`] for that much.
pub(crate) fn u32_at(table: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([table[at], table[at + 1], table[at + 2], table[at + 3]])
}
