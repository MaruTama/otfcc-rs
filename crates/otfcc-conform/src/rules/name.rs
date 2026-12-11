//! Rules of the `name` chapter.
use crate::sfnt::Sfnt;
use crate::{Document, Outcome, Requirement, Rule, Source};
use otfcc_binary::{FontReader, ReadError};

const fn name(section: &'static str) -> Source {
    Source {
        document: Document::OpenType,
        chapter: "name",
        section,
    }
}

struct Record {
    platform: u16,
    encoding: u16,
    language: u16,
    id: u16,
    length: u16,
    offset: u16,
}

impl Record {
    fn describe(&self) -> String {
        format!(
            "platform {}, encoding {}, language 0x{:04X}, name ID {}",
            self.platform, self.encoding, self.language, self.id
        )
    }
}

struct Names<'a> {
    table: &'a [u8],
    version: u16,
    storage: u16,
    records: Vec<Record>,
    /// `langTagCount`, in a version 1 table.
    language_tags: Option<u16>,
}

impl<'a> Names<'a> {
    fn of(font: &Sfnt<'a>) -> Result<Self, Outcome> {
        let table = font.need(b"name", 0)?;
        Self::parse(table).map_err(|_| {
            Outcome::Undecided("'name' ends inside its header or its records".to_owned())
        })
    }

    fn parse(table: &'a [u8]) -> Result<Self, ReadError> {
        let mut r = FontReader::new(table);
        let version = r.u16()?;
        let count = r.u16()?;
        let storage = r.u16()?;
        let mut records = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            records.push(Record {
                platform: r.u16()?,
                encoding: r.u16()?,
                language: r.u16()?,
                id: r.u16()?,
                length: r.u16()?,
                offset: r.u16()?,
            });
        }
        let language_tags = if version == 1 { Some(r.u16()?) } else { None };
        Ok(Names {
            table,
            version,
            storage,
            records,
            language_tags,
        })
    }

    /// The string of `record`, if the table holds all of it.
    fn string(&self, record: &Record) -> Option<&'a [u8]> {
        let start = usize::from(self.storage) + usize::from(record.offset);
        self.table.get(start..start + usize::from(record.length))
    }
}

pub(crate) const RECORDS_SORTED: Rule = Rule {
    id: "name/records-sorted",
    source: name("Name records"),
    requirement: Requirement::Must,
    summary: "Name records must be sorted by platform ID, then encoding ID, then language ID, then name ID.",
    quote: "name records must be sorted first by platform ID, then by platform-specific encoding ID, then by language ID, and then by name ID",
    check: |font| {
        let names = Names::of(font)?;
        let key = |record: &Record| (record.platform, record.encoding, record.language, record.id);
        Ok(names
            .records
            .windows(2)
            .filter(|pair| key(&pair[0]) > key(&pair[1]))
            .map(|pair| format!("{} comes before {}", pair[0].describe(), pair[1].describe()))
            .collect())
    },
};

pub(crate) const VERSION_0_LANGUAGE_IDS: Rule = Rule {
    id: "name/version-0-language-ids",
    source: name("Name records"),
    requirement: Requirement::Must,
    summary: "A version 0 naming table must use only language IDs less than 0x8000.",
    quote: "A version 0 naming table must use only language ID values less than 0x8000",
    check: |font| {
        let names = Names::of(font)?;
        if names.version != 0 {
            return Err(Outcome::NotApplicable(
                "the 'name' table is not version 0".to_owned(),
            ));
        }
        Ok(names
            .records
            .iter()
            .filter(|record| record.language >= 0x8000)
            .map(Record::describe)
            .collect())
    },
};

pub(crate) const LANGUAGE_TAG_RANGE: Rule = Rule {
    id: "name/language-tag-range",
    source: name("Naming table version 1"),
    requirement: Requirement::Must,
    summary: "A language ID of 0x8000 or more must have a language-tag record.",
    quote: "language IDs associated with language-tag records must be within the range 0x8000 to 0x8000 + langTagCount - 1",
    check: |font| {
        let names = Names::of(font)?;
        let Some(tags) = names.language_tags else {
            return Err(Outcome::NotApplicable(
                "the 'name' table is not version 1".to_owned(),
            ));
        };
        Ok(names
            .records
            .iter()
            .filter(|record| u32::from(record.language) >= 0x8000 + u32::from(tags))
            .map(|record| format!("{}, with {tags} language tags", record.describe()))
            .collect())
    },
};

pub(crate) const STRINGS_IN_TABLE: Rule = Rule {
    id: "name/strings-in-table",
    source: name("Name records"),
    requirement: Requirement::Defined,
    summary: "A name record's offset and length name bytes of the table's string storage.",
    quote: "String offset from start of storage area (in bytes).",
    check: |font| {
        let names = Names::of(font)?;
        Ok(names
            .records
            .iter()
            .filter(|record| names.string(record).is_none())
            .map(|record| {
                format!(
                    "{}: {} bytes at offset {} of the storage, which starts at {} in a table of {} bytes",
                    record.describe(),
                    record.length,
                    record.offset,
                    names.storage,
                    names.table.len()
                )
            })
            .collect())
    },
};

pub(crate) const UNICODE_UTF16: Rule = Rule {
    id: "name/unicode-utf16",
    source: name("Unicode platform (platform ID = 0)"),
    requirement: Requirement::Must,
    summary: "Strings for the Unicode platform must be encoded in UTF-16BE.",
    quote: "Strings for the Unicode platform must be encoded in UTF-16BE.",
    check: |font| {
        let names = Names::of(font)?;
        Ok(names
            .records
            .iter()
            .filter(|record| record.platform == 0)
            .filter_map(|record| Some((record, names.string(record)?)))
            .filter(|(_, string)| {
                let units = string
                    .chunks_exact(2)
                    .map(|unit| u16::from_be_bytes([unit[0], unit[1]]));
                string.len() % 2 != 0 || char::decode_utf16(units).any(|unit| unit.is_err())
            })
            .map(|(record, _)| record.describe())
            .collect())
    },
};
