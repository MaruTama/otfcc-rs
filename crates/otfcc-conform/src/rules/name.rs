//! Rules of the `name` chapter.
use crate::sfnt::{Sfnt, u16_at};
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
    /// Whether the chapter calls for UTF-16BE in this record's string.
    fn is_utf16(&self) -> bool {
        self.platform == 0 || self.platform == 3 && !matches!(self.encoding, 3..=5)
    }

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
    /// The length and offset of each language-tag string, in a version 1
    /// table.
    language_tags: Option<Vec<(u16, u16)>>,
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
        let language_tags = if version == 1 {
            let count = r.u16()?;
            let mut tags = Vec::with_capacity(usize::from(count));
            for _ in 0..count {
                tags.push((r.u16()?, r.u16()?));
            }
            Some(tags)
        } else {
            None
        };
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
        self.stored(record.length, record.offset)
    }

    fn stored(&self, length: u16, offset: u16) -> Option<&'a [u8]> {
        let start = usize::from(self.storage) + usize::from(offset);
        self.table.get(start..start + usize::from(length))
    }

    /// The string of `record` as text, where this crate can tell its
    /// encoding: UTF-16BE, or one byte for each character on the Macintosh
    /// platform. `None` is a string in another encoding, a string that is
    /// not well formed, or one the table does not hold.
    fn text(&self, record: &Record) -> Option<String> {
        let string = self.string(record)?;
        if record.is_utf16() {
            utf16(string)
        } else if record.platform == 1 {
            Some(string.iter().map(|&byte| char::from(byte)).collect())
        } else {
            None
        }
    }

    /// The records of name ID `id` with their text.
    fn texts(&self, id: u16) -> impl Iterator<Item = (&Record, String)> {
        self.records
            .iter()
            .filter(move |record| record.id == id)
            .filter_map(|record| Some((record, self.text(record)?)))
    }
}

fn utf16(string: &[u8]) -> Option<String> {
    if !string.len().is_multiple_of(2) {
        return None;
    }
    let units = string
        .chunks_exact(2)
        .map(|unit| u16::from_be_bytes([unit[0], unit[1]]));
    char::decode_utf16(units).collect::<Result<_, _>>().ok()
}

/// Whether `text` holds only what a PostScript name may: the printable
/// ASCII characters other than ten delimiters.
fn is_postscript_name(text: &str) -> bool {
    text.chars()
        .all(|c| ('!'..='~').contains(&c) && !"[](){}<>/%".contains(c))
}

/// Whether `text` begins with "Version", a space, digits, a period and a
/// digit, in any case.
fn begins_with_version(text: &str) -> bool {
    let Some((word, rest)) = text.split_at_checked(8) else {
        return false;
    };
    let digits = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    word.eq_ignore_ascii_case("Version ")
        && digits.len() < rest.len()
        && digits
            .strip_prefix('.')
            .is_some_and(|minor| minor.starts_with(|c: char| c.is_ascii_digit()))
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
        let Some(tags) = names.language_tags.as_ref().map(Vec::len) else {
            return Err(Outcome::NotApplicable(
                "the 'name' table is not version 1".to_owned(),
            ));
        };
        Ok(names
            .records
            .iter()
            .filter(|record| usize::from(record.language) >= 0x8000 + tags)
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

fn utf16_rule(font: &Sfnt<'_>, platform: u16) -> crate::Checked {
    let names = Names::of(font)?;
    Ok(names
        .records
        .iter()
        .filter(|record| record.platform == platform && record.is_utf16())
        .filter_map(|record| Some((record, names.string(record)?)))
        .filter(|(_, string)| utf16(string).is_none())
        .map(|(record, _)| record.describe())
        .collect())
}

pub(crate) const UNICODE_UTF16: Rule = Rule {
    id: "name/unicode-utf16",
    source: name("Unicode platform (platform ID = 0)"),
    requirement: Requirement::Must,
    summary: "Strings for the Unicode platform must be encoded in UTF-16BE.",
    quote: "Strings for the Unicode platform must be encoded in UTF-16BE.",
    check: |font| utf16_rule(font, 0),
};

pub(crate) const WINDOWS_UTF16: Rule = Rule {
    id: "name/windows-utf16",
    source: name("Windows platform (platform ID= 3)"),
    requirement: Requirement::Must,
    summary: "Strings for the Windows platform must be encoded in UTF-16BE, except under encoding IDs 3, 4 and 5.",
    quote: "Otherwise, all string data for platform 3 must be encoded in UTF-16BE.",
    check: |font| utf16_rule(font, 3),
};

pub(crate) const LANGUAGE_TAG_UTF16: Rule = Rule {
    id: "name/language-tag-utf16",
    source: name("Naming table version 1"),
    requirement: Requirement::Must,
    summary: "Language-tag strings must be encoded in UTF-16BE.",
    quote: "Language-tag strings stored in the naming table must be encoded in UTF-16BE.",
    check: |font| {
        let names = Names::of(font)?;
        let Some(tags) = &names.language_tags else {
            return Err(Outcome::NotApplicable(
                "the 'name' table is not version 1".to_owned(),
            ));
        };
        let mut failures = Vec::new();
        for (i, &(length, offset)) in tags.iter().enumerate() {
            let Some(string) = names.stored(length, offset) else {
                return Err(Outcome::Undecided(format!(
                    "language tag {i} is not inside the 'name' table"
                )));
            };
            if utf16(string).is_none() {
                failures.push(format!("language tag {i}"));
            }
        }
        Ok(failures)
    },
};

/// Whether `text` holds digits, a period and a digit.
fn holds_version_number(text: &str) -> bool {
    text.match_indices('.').any(|(at, _)| {
        text[..at].ends_with(|c: char| c.is_ascii_digit())
            && text[at + 1..].starts_with(|c: char| c.is_ascii_digit())
    })
}

pub(crate) const VERSION_NUMBER: Rule = Rule {
    id: "name/version-number",
    source: name("Name IDs"),
    requirement: Requirement::Must,
    summary: "The version string (name ID 5) must hold a version number: digits, a period, digits.",
    quote: "The string must contain a version number of the following form: one or more digits (0-9) of value less than 65,535, followed by a period, followed by one or more digits of value less than 65,535.",
    check: |font| {
        let names = Names::of(font)?;
        Ok(names
            .texts(5)
            .filter(|(_, text)| !holds_version_number(text))
            .map(|(record, text)| format!("{}: {text:?}", record.describe()))
            .collect())
    },
};

pub(crate) const NAME_ID_15_RESERVED: Rule = Rule {
    id: "name/name-id-15-reserved",
    source: name("Name IDs"),
    requirement: Requirement::Defined,
    summary: "Name ID 15 is reserved.",
    quote: "15 | Reserved.",
    check: |font| {
        let names = Names::of(font)?;
        Ok(names
            .records
            .iter()
            .filter(|record| record.id == 15)
            .map(Record::describe)
            .collect())
    },
};

pub(crate) const WINDOWS_ENCODING_RESERVED: Rule = Rule {
    id: "name/windows-encoding-reserved",
    source: name("Windows platform (platform ID= 3)"),
    requirement: Requirement::Defined,
    summary: "Encoding IDs 7, 8 and 9 of the Windows platform are reserved.",
    quote: "7 | Reserved |",
    check: |font| {
        let names = Names::of(font)?;
        Ok(names
            .records
            .iter()
            .filter(|record| record.platform == 3 && matches!(record.encoding, 7..=9))
            .map(Record::describe)
            .collect())
    },
};

pub(crate) const VERSION_STRING: Rule = Rule {
    id: "name/version-string",
    source: name("Name IDs"),
    requirement: Requirement::Should,
    summary: "The version string (name ID 5) should begin with \"Version\", a space, and a number with a period in it.",
    quote: "Should begin with the pattern “Version <number>.<number>” (upper case, lower case, or mixed, with a space between “Version” and the number).",
    check: |font| {
        let names = Names::of(font)?;
        Ok(names
            .texts(5)
            .filter(|(_, text)| !begins_with_version(text))
            .map(|(record, text)| format!("{}: {text:?}", record.describe()))
            .collect())
    },
};

pub(crate) const POSTSCRIPT_NAME: Rule = Rule {
    id: "name/postscript-name",
    source: name("Name IDs"),
    requirement: Requirement::Must,
    summary: "The PostScript name (name ID 6) must be at most 63 characters, all printable ASCII other than [ ] ( ) { } < > / %.",
    quote: "the name string must be no longer than 63 characters and restricted to the printable ASCII subset, codes 33 to 126, except for the 10 characters '[', ']', '(', ')', '{', '}', '<', '>', '/', '%'",
    check: |font| {
        let names = Names::of(font)?;
        Ok(names
            .texts(6)
            .filter(|(_, text)| text.chars().count() > 63 || !is_postscript_name(text))
            .map(|(record, text)| format!("{}: {text:?}", record.describe()))
            .collect())
    },
};

pub(crate) const CID_FINDFONT_NAME: Rule = Rule {
    id: "name/cid-findfont-name",
    source: name("Name IDs"),
    requirement: Requirement::Must,
    summary: "The PostScript CID findfont name (name ID 20) must be printable ASCII other than [ ] ( ) { } < > / %.",
    quote: "this name string must be restricted to the printable ASCII subset, codes 33 through 126, except for the 10 characters: '[', ']', '(', ')', '{', '}', '<', '>', '/', '%'",
    check: |font| {
        let names = Names::of(font)?;
        Ok(names
            .texts(20)
            .filter(|(_, text)| !is_postscript_name(text))
            .map(|(record, text)| format!("{}: {text:?}", record.describe()))
            .collect())
    },
};

pub(crate) const VARIATIONS_PREFIX_IDENTICAL: Rule = Rule {
    id: "name/variations-prefix-identical",
    source: name("Name IDs"),
    requirement: Requirement::Must,
    summary: "All strings of the Variations PostScript Name Prefix (name ID 25) must be the same.",
    quote: "All name strings for name ID 25 within a font, when converted to ASCII, must be identical.",
    check: |font| {
        let names = Names::of(font)?;
        let mut texts = names.texts(25);
        let Some((_, first)) = texts.next() else {
            return Ok(Vec::new());
        };
        Ok(texts
            .filter(|(_, text)| *text != first)
            .map(|(record, text)| format!("{}: {text:?}, not {first:?}", record.describe()))
            .collect())
    },
};

pub(crate) const WWS_NAMES_WITH_BIT_8: Rule = Rule {
    id: "name/wws-names-with-bit-8",
    source: name("Name IDs"),
    requirement: Requirement::Should,
    summary: "A font with a WWS family or subfamily name (name ID 21 or 22) should not set bit 8 of OS/2.fsSelection.",
    quote: "Conversely, if an entry for this ID is included, bit 8 should not be set.",
    check: |font| {
        let names = Names::of(font)?;
        let selection = u16_at(font.need(b"OS/2", 64)?, 62);
        if selection & 0x100 == 0 {
            return Ok(Vec::new());
        }
        Ok(names
            .records
            .iter()
            .filter(|record| matches!(record.id, 21 | 22))
            .map(|record| {
                format!(
                    "{}, and fsSelection is 0x{selection:04X}",
                    record.describe()
                )
            })
            .collect())
    },
};

pub(crate) const SUBFAMILY_MATCHES_FS_SELECTION: Rule = Rule {
    id: "name/subfamily-matches-fs-selection",
    source: name("Name IDs"),
    requirement: Requirement::Should,
    summary: "A Font Subfamily name of Regular, Italic, Bold or Bold Italic in US English should have bits 0 and 5 of OS/2.fsSelection to match.",
    quote: "This four-way distinction should also be reflected in the OS/2.fsSelection field, using bits 0 and 5.",
    check: |font| {
        let names = Names::of(font)?;
        let selection = u16_at(font.need(b"OS/2", 64)?, 62);
        let (italic, bold) = (selection & 0x01 != 0, selection & 0x20 != 0);
        Ok(names
            .texts(2)
            .filter(|(record, _)| record.platform == 3 && record.language == 0x409)
            .filter_map(|(record, text)| {
                let named = match text.as_str() {
                    "Regular" => (false, false),
                    "Italic" => (true, false),
                    "Bold" => (false, true),
                    "Bold Italic" => (true, true),
                    _ => return None,
                };
                (named != (italic, bold)).then(|| {
                    format!(
                        "{} is {text:?}, and fsSelection is 0x{selection:04X}",
                        record.describe()
                    )
                })
            })
            .collect())
    },
};

pub(crate) const WINDOWS_ENCODING_MATCHES_CMAP: Rule = Rule {
    id: "name/windows-encoding-matches-cmap",
    source: name("Windows platform (platform ID= 3)"),
    requirement: Requirement::Should,
    summary: "The encoding ID of a Windows name record should be the encoding ID of a Windows 'cmap' subtable.",
    quote: "Encoding IDs for platform 3 'name' entries should match the encoding IDs used for platform 3 subtables in the 'cmap' table.",
    check: |font| {
        let names = Names::of(font)?;
        let encodings: Vec<u16> = super::cmap::encodings(font)?
            .into_iter()
            .filter(|&(platform, _)| platform == 3)
            .map(|(_, encoding)| encoding)
            .collect();
        if encodings.is_empty() {
            return Err(Outcome::NotApplicable(
                "the 'cmap' table has no subtable for the Windows platform".to_owned(),
            ));
        }
        Ok(names
            .records
            .iter()
            .filter(|record| record.platform == 3 && !encodings.contains(&record.encoding))
            .map(|record| format!("{}, and 'cmap' has {encodings:?}", record.describe()))
            .collect())
    },
};

pub(crate) const RESERVED_NAME_IDS: Rule = Rule {
    id: "name/reserved-name-ids",
    source: name("Name IDs"),
    requirement: Requirement::Defined,
    summary: "Name IDs 26 to 255 are reserved.",
    quote: "Name IDs 26 to 255, inclusive, are reserved for future standard names.",
    check: |font| {
        let names = Names::of(font)?;
        Ok(names
            .records
            .iter()
            .filter(|record| (26..=255).contains(&record.id))
            .map(Record::describe)
            .collect())
    },
};
