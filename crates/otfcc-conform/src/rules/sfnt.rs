//! Rules of the chapter "The OpenType Font File" (`otff`).
use crate::sfnt::{Sfnt, TableRecord, checksum};
use crate::{Document, Outcome, Requirement, Rule, Source};

const fn otff(section: &'static str) -> Source {
    Source {
        document: Document::OpenType,
        chapter: "otff",
        section,
    }
}

const DATA_TYPES: Source = otff("Data Types");
const DIRECTORY: Source = otff("Table Directory");
const CHECKSUMS: Source = otff("Calculating Checksums");

/// Where `checksumAdjustment` starts in the `head` table.
const ADJUSTMENT: usize = 8;

pub(crate) const VERSION: Rule = Rule {
    id: "sfnt/version",
    source: DIRECTORY,
    requirement: Requirement::Should,
    summary: "sfntVersion should be 0x00010000 in a font with TrueType outlines and 'OTTO' in a font with CFF data.",
    quote: "OpenType fonts that contain TrueType outlines should use the value of 0x00010000 for sfntVersion.",
    check: |font| {
        let tag = font.version.to_be_bytes();
        let found = match &tag {
            b"OTTO" => "'OTTO'".to_owned(),
            _ => format!("0x{:08X}", font.version),
        };
        let failure = match &tag {
            [0, 1, 0, 0] if font.has(b"CFF ") || font.has(b"CFF2") => "the font has CFF data",
            b"OTTO" if font.has(b"glyf") => "the font has TrueType outlines",
            [0, 1, 0, 0] | b"OTTO" => return Ok(Vec::new()),
            _ => "the specification defines 0x00010000 and 'OTTO'",
        };
        Ok(vec![format!("sfntVersion is {found}; {failure}")])
    },
};

pub(crate) const TAG_BYTES: Rule = Rule {
    id: "sfnt/tag-bytes",
    source: DATA_TYPES,
    requirement: Requirement::Must,
    summary: "Each byte of a tag must be in the range 0x20 to 0x7E.",
    quote: "Each byte within the array must have a value in the range 0x20 to 0x7E.",
    check: |font| {
        Ok(font
            .records
            .iter()
            .filter(|record| !record.tag.iter().all(|byte| (0x20..=0x7E).contains(byte)))
            .map(|record| format!("the tag '{}' has a byte outside the range", record.name()))
            .collect())
    },
};

pub(crate) const TAG_PADDING: Rule = Rule {
    id: "sfnt/tag-padding",
    source: DATA_TYPES,
    requirement: Requirement::Must,
    summary: "A tag must have one to four non-space characters, padded with trailing spaces.",
    quote: "A space character must not be followed by a non-space character.",
    check: |font| {
        Ok(font
            .records
            .iter()
            .filter(|record| {
                let name = record.tag.trim_ascii_end();
                name.is_empty() || name.contains(&b' ')
            })
            .map(|record| format!("the tag '{}'", record.name()))
            .collect())
    },
};

pub(crate) const REQUIRED_TABLES: Rule = Rule {
    id: "sfnt/required-tables",
    source: otff("Font Tables, Required Tables"),
    requirement: Requirement::Must,
    summary: "A font needs the tables cmap, head, hhea, hmtx, maxp, name, OS/2 and post.",
    quote: "the following tables are required for the font to function correctly",
    check: |font| {
        let required: [&[u8; 4]; 8] = [
            b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post",
        ];
        Ok(required
            .iter()
            .filter(|tag| !font.has(tag))
            .map(|tag| format!("the font has no '{}' table", tag.escape_ascii()))
            .collect())
    },
};

pub(crate) const TABLE_RECORDS_SORTED: Rule = Rule {
    id: "sfnt/table-records-sorted",
    source: DIRECTORY,
    requirement: Requirement::Must,
    summary: "The table records must be sorted in ascending order by tag.",
    quote: "The records in the array must be sorted in ascending order by tag.",
    check: |font| {
        Ok(font
            .records
            .windows(2)
            .filter(|pair| pair[0].tag > pair[1].tag)
            .map(|pair| format!("'{}' comes before '{}'", pair[0].name(), pair[1].name()))
            .collect())
    },
};

pub(crate) const TABLE_TAGS_UNIQUE: Rule = Rule {
    id: "sfnt/table-tags-unique",
    source: DIRECTORY,
    requirement: Requirement::Should,
    summary: "A font should have at most one table record using a given tag.",
    quote: "a font resource should have at most one table record using a given tag",
    check: |font| {
        let mut tags: Vec<_> = font.records.iter().map(|record| record.tag).collect();
        tags.sort_unstable();
        let mut repeated: Vec<_> = tags
            .windows(2)
            .filter(|pair| pair[0] == pair[1])
            .map(|pair| pair[0])
            .collect();
        repeated.dedup();
        Ok(repeated
            .iter()
            .map(|tag| format!("'{}' has more than one record", tag.escape_ascii()))
            .collect())
    },
};

pub(crate) const TABLE_IN_FILE: Rule = Rule {
    id: "sfnt/table-in-file",
    source: DIRECTORY,
    requirement: Requirement::Defined,
    summary: "A table record's offset and length name bytes of the font file.",
    quote: "Offset from beginning of font file.",
    check: |font| {
        Ok(font
            .records
            .iter()
            .filter(|record| font.table(record).is_none())
            .map(|record| {
                format!(
                    "'{}' is {} bytes at offset {}, in a file of {} bytes",
                    record.name(),
                    record.length,
                    record.offset,
                    font.data.len()
                )
            })
            .collect())
    },
};

pub(crate) const TABLE_ALIGNMENT: Rule = Rule {
    id: "sfnt/table-alignment",
    source: DIRECTORY,
    requirement: Requirement::Must,
    summary: "All tables must begin on four-byte boundaries.",
    quote: "All tables must begin on four-byte boundaries",
    check: |font| {
        Ok(font
            .records
            .iter()
            .filter(|record| record.offset % 4 != 0)
            .map(|record| format!("'{}' begins at offset {}", record.name(), record.offset))
            .collect())
    },
};

pub(crate) const TABLES_OVERLAP: Rule = Rule {
    id: "sfnt/tables-overlap",
    source: DIRECTORY,
    requirement: Requirement::Should,
    summary: "The ranges of distinct tables should not overlap.",
    quote: "tables should be arranged contiguously without overlapping the ranges of distinct tables",
    check: |font| {
        let mut tables: Vec<(u64, u64, &TableRecord)> = font
            .records
            .iter()
            .filter(|record| record.length > 0)
            .map(|record| {
                let start = u64::from(record.offset);
                (start, start + u64::from(record.length), record)
            })
            .collect();
        tables.sort_unstable_by_key(|&(start, end, _)| (start, end));
        Ok(tables
            .windows(2)
            .filter(|pair| pair[1].0 < pair[0].1)
            .map(|pair| format!("'{}' and '{}'", pair[0].2.name(), pair[1].2.name()))
            .collect())
    },
};

pub(crate) const STAT_IN_VARIABLE_FONT: Rule = Rule {
    id: "sfnt/stat-in-variable-font",
    source: otff("Font Tables, OpenType Font Variations"),
    requirement: Requirement::Must,
    summary: "A variable font needs the STAT table.",
    quote: "Note that the STAT table is required in variable fonts.",
    check: |font| {
        if !font.has(b"fvar") {
            return Err(Outcome::NotApplicable(
                "the font has no 'fvar' table".to_owned(),
            ));
        }
        Ok(if font.has(b"STAT") {
            Vec::new()
        } else {
            vec!["the font has 'fvar' and no 'STAT' table".to_owned()]
        })
    },
};

pub(crate) const PADDING_ZERO: Rule = Rule {
    id: "sfnt/padding-zero",
    source: DIRECTORY,
    requirement: Requirement::Must,
    summary: "Any remaining space between tables must be padded with zeros.",
    quote: "any remaining space between tables must be padded with zeros",
    check: |font| {
        let mut tables: Vec<(usize, usize, &TableRecord)> = font
            .records
            .iter()
            .filter_map(|record| {
                let start = usize::try_from(record.offset).ok()?;
                Some((start, start + font.table(record)?.len(), record))
            })
            .collect();
        tables.sort_unstable_by_key(|&(start, end, _)| (start, end));
        let mut failures = Vec::new();
        for pair in tables.windows(2) {
            let (_, end, record) = pair[0];
            let (next, ..) = pair[1];
            let Some(gap) = font.data.get(end..next) else {
                continue;
            };
            if let Some(at) = gap.iter().position(|&byte| byte != 0) {
                failures.push(format!(
                    "the byte at offset {}, after '{}', is 0x{:02X}",
                    end + at,
                    record.name(),
                    gap[at]
                ));
            }
        }
        Ok(failures)
    },
};

pub(crate) const SEARCH_FIELDS: Rule = Rule {
    id: "sfnt/search-fields",
    source: DIRECTORY,
    requirement: Requirement::Should,
    summary: "searchRange, entrySelector and rangeShift should hold the values derived from numTables.",
    quote: "should continue to provide valid values for these fields",
    check: |font| {
        let Ok(num_tables) = u32::try_from(font.records.len()) else {
            return Err(Outcome::Undecided(
                "numTables does not fit in 32 bits".to_owned(),
            ));
        };
        if num_tables == 0 {
            return Err(Outcome::NotApplicable("the font has no tables".to_owned()));
        }
        let entry_selector = num_tables.ilog2();
        let search_range = (1 << entry_selector) * 16;
        let range_shift = num_tables * 16 - search_range;
        let fields = [
            ("searchRange", font.search_range, search_range),
            ("entrySelector", font.entry_selector, entry_selector),
            ("rangeShift", font.range_shift, range_shift),
        ];
        Ok(fields
            .iter()
            .filter(|&&(_, found, expected)| u32::from(found) != expected)
            .map(|(name, found, expected)| {
                format!("{name} is {found}; {num_tables} tables call for {expected}")
            })
            .collect())
    },
};

/// The checksum of `record`'s table as the specification computes it, or
/// `None` when the file does not hold the whole table.
fn table_checksum(font: &Sfnt<'_>, record: &TableRecord) -> Option<u32> {
    let table = font.table(record)?;
    if &record.tag != b"head" {
        return Some(checksum(table));
    }
    let mut head = table.to_vec();
    if let Some(adjustment) = head.get_mut(ADJUSTMENT..ADJUSTMENT + 4) {
        adjustment.fill(0);
    }
    Some(checksum(&head))
}

pub(crate) const TABLE_CHECKSUM: Rule = Rule {
    id: "sfnt/table-checksum",
    source: CHECKSUMS,
    requirement: Requirement::Defined,
    summary: "A table record's checksum is the sum of the table's uint32 units, with checksumAdjustment taken as zero in 'head'.",
    quote: "Table checksums are the unsigned sum of the uint32 units of a given table.",
    check: |font| {
        Ok(font
            .records
            .iter()
            .filter_map(|record| {
                let computed = table_checksum(font, record)?;
                (computed != record.checksum).then(|| {
                    format!(
                        "'{}' records 0x{:08X}; the table sums to 0x{computed:08X}",
                        record.name(),
                        record.checksum
                    )
                })
            })
            .collect())
    },
};

pub(crate) const CHECKSUM_ADJUSTMENT: Rule = Rule {
    id: "head/checksum-adjustment",
    source: CHECKSUMS,
    requirement: Requirement::Defined,
    summary: "checksumAdjustment is 0xB1B0AFBA minus the checksum of the entire font with the field set to zero.",
    quote: "0xB1B0AFBA",
    check: |font| {
        let Some(record) = font.record(b"head") else {
            return Err(Outcome::NotApplicable(
                "the font has no 'head' table".to_owned(),
            ));
        };
        let field = usize::try_from(record.offset)
            .ok()
            .and_then(|offset| offset.checked_add(ADJUSTMENT))
            .and_then(|start| Some(start..start.checked_add(4)?));
        let mut file = font.data.to_vec();
        let Some(field) = field.and_then(|range| file.get_mut(range)) else {
            return Err(Outcome::Undecided(
                "the file ends before checksumAdjustment in 'head'".to_owned(),
            ));
        };
        let found = u32::from_be_bytes([field[0], field[1], field[2], field[3]]);
        field.fill(0);
        let expected = 0xB1B0_AFBA_u32.wrapping_sub(checksum(&file));
        Ok(if found == expected {
            Vec::new()
        } else {
            vec![format!(
                "checksumAdjustment is 0x{found:08X}; the file calls for 0x{expected:08X}"
            )]
        })
    },
};
