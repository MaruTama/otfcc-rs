//! Rules of the `cmap` chapter.
use crate::sfnt::Sfnt;
use crate::{Checked, Document, Outcome, Requirement, Rule, Source};
use otfcc_binary::{FontReader, ReadError};

const fn cmap(section: &'static str) -> Source {
    Source {
        document: Document::OpenType,
        chapter: "cmap",
        section,
    }
}

const ENCODINGS: Source = cmap("Encoding records and encodings");
const UNICODE: Source = cmap("Unicode platform (platform ID = 0)");
const WINDOWS: Source = cmap("Windows platform (platform ID = 3)");
const FORMAT_4: Source = cmap("Format 4: Segment mapping to delta values");
const FORMAT_14: Source = cmap("Format 14: Unicode variation sequences");
const DEFAULT_UVS: Source = cmap("Default UVS table");
const NON_DEFAULT_UVS: Source = cmap("Non-Default UVS table");

/// An encoding record and the start of its subtable.
struct Subtable<'a> {
    platform: u16,
    encoding: u16,
    offset: u32,
    /// `None` is a format the specification does not define.
    header: Option<Header>,
    table: FontReader<'a>,
}

struct Header {
    format: u16,
    length: u32,
    /// Format 14 has no such field and counts as language 0.
    language: u32,
    /// The `reserved` field of formats 8, 10, 12 and 13.
    reserved: Option<u16>,
}

impl<'a> Subtable<'a> {
    fn format(&self) -> Option<u16> {
        self.header.as_ref().map(|header| header.format)
    }

    fn describe(&self) -> String {
        let format = self.format().map_or_else(
            || "an undefined format".to_owned(),
            |f| format!("format {f}"),
        );
        format!(
            "platform {}, encoding {}: {format} at offset {}",
            self.platform, self.encoding, self.offset
        )
    }

    /// A reader `at` bytes into the subtable.
    fn reader(&self, at: usize) -> Result<FontReader<'a>, ReadError> {
        self.table.at(self.offset as usize + at)
    }
}

fn header(subtable: &mut FontReader<'_>) -> Result<Option<Header>, ReadError> {
    let format = subtable.u16()?;
    Ok(Some(match format {
        0 | 2 | 4 | 6 => Header {
            format,
            length: u32::from(subtable.u16()?),
            language: u32::from(subtable.u16()?),
            reserved: None,
        },
        8 | 10 | 12 | 13 => Header {
            format,
            reserved: Some(subtable.u16()?),
            length: subtable.u32()?,
            language: subtable.u32()?,
        },
        14 => Header {
            format,
            length: subtable.u32()?,
            language: 0,
            reserved: None,
        },
        _ => return Ok(None),
    }))
}

fn parse(table: &[u8]) -> Result<Vec<Subtable<'_>>, ReadError> {
    let cmap = FontReader::new(table);
    let mut records = cmap.at(2)?;
    let count = records.u16()?;
    let mut subtables = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let platform = records.u16()?;
        let encoding = records.u16()?;
        let offset = records.u32()?;
        subtables.push(Subtable {
            platform,
            encoding,
            offset,
            header: header(&mut cmap.at(offset as usize)?)?,
            table: cmap,
        });
    }
    Ok(subtables)
}

fn subtables<'a>(font: &Sfnt<'a>) -> Result<Vec<Subtable<'a>>, Outcome> {
    parse(font.need(b"cmap", 0)?).map_err(|_| {
        Outcome::Undecided(
            "'cmap' ends inside its encoding records or a subtable header".to_owned(),
        )
    })
}

/// The platform and encoding IDs of the encoding records.
pub(crate) fn encodings(font: &Sfnt<'_>) -> Result<Vec<(u16, u16)>, Outcome> {
    Ok(subtables(font)?
        .iter()
        .map(|subtable| (subtable.platform, subtable.encoding))
        .collect())
}

/// The subtables that break `broken`, a test of the encoding record and
/// the format.
fn records_that(font: &Sfnt<'_>, broken: fn(u16, u16, u16) -> bool) -> Checked {
    Ok(subtables(font)?
        .iter()
        .filter(|subtable| {
            subtable
                .format()
                .is_some_and(|format| broken(subtable.platform, subtable.encoding, format))
        })
        .map(Subtable::describe)
        .collect())
}

/// The subtables of a format in `formats`, each once however many encoding
/// records name it.
fn of_formats<'a>(font: &Sfnt<'a>, formats: &[u16]) -> Result<Vec<Subtable<'a>>, Outcome> {
    let mut subtables = subtables(font)?;
    subtables.retain(|subtable| subtable.format().is_some_and(|f| formats.contains(&f)));
    subtables.sort_by_key(|subtable| subtable.offset);
    subtables.dedup_by_key(|subtable| subtable.offset);
    if subtables.is_empty() {
        return Err(Outcome::NotApplicable(format!(
            "'cmap' has no subtable of format {formats:?}"
        )));
    }
    Ok(subtables)
}

fn truncated(subtable: &Subtable<'_>) -> Outcome {
    Outcome::Undecided(format!(
        "'cmap' ends inside the subtable of {}",
        subtable.describe()
    ))
}

/// What `check` finds in each subtable of a format in `formats`.
fn each_subtable(
    font: &Sfnt<'_>,
    formats: &[u16],
    check: fn(&Subtable<'_>, &mut Vec<String>) -> Result<(), ReadError>,
) -> Checked {
    let mut failures = Vec::new();
    for subtable in &of_formats(font, formats)? {
        let mut found = Vec::new();
        check(subtable, &mut found).map_err(|_| truncated(subtable))?;
        failures.extend(
            found
                .into_iter()
                .map(|failure| format!("{}: {failure}", subtable.describe())),
        );
    }
    Ok(failures)
}

type Key = (u16, u16, u32);

fn describe((platform, encoding, language): Key) -> String {
    format!("platform {platform}, encoding {encoding}, language {language}")
}

pub(crate) const ENCODING_RECORDS_SORTED: Rule = Rule {
    id: "cmap/encoding-records-sorted",
    source: ENCODINGS,
    requirement: Requirement::Must,
    summary: "The encoding records must be sorted by platform ID, then encoding ID, then the subtable's language, and each combination may appear only once.",
    quote: "Each platform ID, platform-specific encoding ID, and subtable language combination may appear only once in the 'cmap' table.",
    check: |font| {
        let mut keys: Vec<Key> = Vec::new();
        for subtable in subtables(font)? {
            let Some(header) = &subtable.header else {
                return Err(Outcome::Undecided(format!(
                    "the subtable at offset {} has a format the specification does not define",
                    subtable.offset
                )));
            };
            keys.push((subtable.platform, subtable.encoding, header.language));
        }
        Ok(keys
            .windows(2)
            .filter(|pair| pair[0] >= pair[1])
            .map(|pair| {
                if pair[0] == pair[1] {
                    format!("{} appears more than once", describe(pair[0]))
                } else {
                    format!("{} comes before {}", describe(pair[0]), describe(pair[1]))
                }
            })
            .collect())
    },
};

pub(crate) const SUBTABLE_IN_TABLE: Rule = Rule {
    id: "cmap/subtable-in-table",
    source: ENCODINGS,
    requirement: Requirement::Defined,
    summary: "A subtable's offset and length name bytes of the 'cmap' table.",
    quote: "Byte offset from beginning of table to the subtable for this encoding.",
    check: |font| {
        Ok(subtables(font)?
            .iter()
            .filter_map(|subtable| Some((subtable, subtable.header.as_ref()?.length)))
            .filter(|(subtable, length)| {
                u64::from(subtable.offset) + u64::from(*length) > subtable.table.len() as u64
            })
            .map(|(subtable, length)| {
                format!(
                    "{} is {length} bytes long in a table of {} bytes",
                    subtable.describe(),
                    subtable.table.len()
                )
            })
            .collect())
    },
};

pub(crate) const FORMAT_14_ENCODING: Rule = Rule {
    id: "cmap/format-14-encoding",
    source: UNICODE,
    requirement: Requirement::Must,
    summary: "A format 14 subtable must be under platform ID 0 and encoding ID 5.",
    quote: "A format 14 subtable must only be used under platform ID 0 and encoding ID 5",
    check: |font| {
        records_that(font, |platform, encoding, format| {
            format == 14 && (platform, encoding) != (0, 5)
        })
    },
};

pub(crate) const UNICODE_BMP_FORMAT: Rule = Rule {
    id: "cmap/unicode-bmp-format",
    source: UNICODE,
    requirement: Requirement::Should,
    summary: "A subtable under platform ID 0 and encoding ID 3 should be of format 4 or 6.",
    quote: "Encoding ID 3 should be used in conjunction with 'cmap' subtable formats 4 or 6.",
    check: |font| {
        records_that(font, |platform, encoding, format| {
            (platform, encoding) == (0, 3) && !matches!(format, 4 | 6)
        })
    },
};

pub(crate) const UNICODE_FULL_FORMAT: Rule = Rule {
    id: "cmap/unicode-full-format",
    source: UNICODE,
    requirement: Requirement::Should,
    summary: "A subtable under platform ID 0 and encoding ID 4 should be of format 10 or 12.",
    quote: "Encoding ID 4 should be used in conjunction with subtable formats 10 or 12.",
    check: |font| {
        records_that(font, |platform, encoding, format| {
            (platform, encoding) == (0, 4) && !matches!(format, 10 | 12)
        })
    },
};

pub(crate) const UNICODE_SEQUENCES_FORMAT: Rule = Rule {
    id: "cmap/unicode-sequences-format",
    source: UNICODE,
    requirement: Requirement::Should,
    summary: "A subtable under platform ID 0 and encoding ID 5 should be of format 14.",
    quote: "encoding ID 5 should only be used with a format 14 subtable",
    check: |font| {
        records_that(font, |platform, encoding, format| {
            (platform, encoding) == (0, 5) && format != 14
        })
    },
};

pub(crate) const FORMAT_13_ENCODING: Rule = Rule {
    id: "cmap/format-13-encoding",
    source: UNICODE,
    requirement: Requirement::Should,
    summary: "Format 13 and the encoding of platform ID 0 and encoding ID 6 should be used only with each other.",
    quote: "Encoding ID 6 should only be used in conjunction with 'cmap' subtable format 13; and subtable format 13 should only be used under platform ID 0 and encoding ID 6.",
    check: |font| {
        records_that(font, |platform, encoding, format| {
            ((platform, encoding) == (0, 6)) != (format == 13)
        })
    },
};

/// Whether the Unicode subtables, those of the Unicode platform and of
/// the Windows encodings 1 and 10, use both formats of `pair`.
fn unicode_formats(font: &Sfnt<'_>, pair: [u16; 2]) -> Checked {
    let subtables = subtables(font)?;
    let of = |format: u16| {
        subtables.iter().find(|subtable| {
            (subtable.platform == 0
                || subtable.platform == 3 && matches!(subtable.encoding, 1 | 10))
                && subtable.format() == Some(format)
        })
    };
    Ok(match (of(pair[0]), of(pair[1])) {
        (Some(a), Some(b)) => vec![format!("{}, and {}", a.describe(), b.describe())],
        _ => Vec::new(),
    })
}

pub(crate) const UNICODE_16_BIT_FORMATS: Rule = Rule {
    id: "cmap/unicode-16-bit-formats",
    source: ENCODINGS,
    requirement: Requirement::Should,
    summary: "The Unicode subtables should not use both format 4 and format 6.",
    quote: "Fonts should not include 16-bit Unicode subtables using both format 4 and format 6",
    check: |font| unicode_formats(font, [4, 6]),
};

pub(crate) const UNICODE_32_BIT_FORMATS: Rule = Rule {
    id: "cmap/unicode-32-bit-formats",
    source: ENCODINGS,
    requirement: Requirement::Should,
    summary: "The Unicode subtables should not use both format 10 and format 12.",
    quote: "fonts should not include 32-bit Unicode subtables using both format 10 and format 12",
    check: |font| unicode_formats(font, [10, 12]),
};

pub(crate) const WINDOWS_ENCODING_RESERVED: Rule = Rule {
    id: "cmap/windows-encoding-reserved",
    source: WINDOWS,
    requirement: Requirement::Defined,
    summary: "Encoding IDs 7, 8 and 9 of the Windows platform are reserved.",
    quote: "3 | 7 | Reserved",
    check: |font| {
        records_that(font, |platform, encoding, _| {
            platform == 3 && matches!(encoding, 7..=9)
        })
    },
};

pub(crate) const WINDOWS_BMP_FORMAT: Rule = Rule {
    id: "cmap/windows-bmp-format",
    source: WINDOWS,
    requirement: Requirement::Must,
    summary: "A subtable under platform ID 3 and encoding ID 1 must be of format 4.",
    quote: "Fonts that support only Unicode BMP characters (U+0000 to U+FFFF) on the Windows platform must use encoding 1 with a format 4 subtable.",
    check: |font| {
        records_that(font, |platform, encoding, format| {
            (platform, encoding) == (3, 1) && format != 4
        })
    },
};

pub(crate) const WINDOWS_FULL_FORMAT: Rule = Rule {
    id: "cmap/windows-full-format",
    source: WINDOWS,
    requirement: Requirement::Must,
    summary: "A subtable under platform ID 3 and encoding ID 10 must be of format 12.",
    quote: "Fonts that support Unicode supplementary-plane characters (U+10000 to U+10FFFF) on the Windows platform must use encoding 10 with a format 12 subtable.",
    check: |font| {
        records_that(font, |platform, encoding, format| {
            (platform, encoding) == (3, 10) && format != 12
        })
    },
};

pub(crate) const CUSTOM_ENCODING_RANGE: Rule = Rule {
    id: "cmap/custom-encoding-range",
    source: cmap("Custom platform (platform ID = 4) and OTF Windows NT compatibility mapping"),
    requirement: Requirement::Must,
    summary: "An encoding ID of platform ID 4 must be in the range 0 to 255.",
    quote: "When platform ID 4 is used, the encoding ID must be set to the Windows charset value (in the range 0 to 255, inclusive)",
    check: |font| {
        records_that(font, |platform, encoding, _| {
            platform == 4 && encoding > 255
        })
    },
};

pub(crate) const LANGUAGE_ZERO: Rule = Rule {
    id: "cmap/language-zero",
    source: cmap("Use of the language field in 'cmap' subtables"),
    requirement: Requirement::Must,
    summary: "The language field of a subtable must be 0 unless the platform ID is 1.",
    quote: "The language field must be set to zero for all 'cmap' subtables whose platform IDs are other than Macintosh (platform ID 1).",
    check: |font| {
        Ok(subtables(font)?
            .iter()
            .filter(|subtable| subtable.platform != 1)
            .filter_map(|subtable| Some((subtable, subtable.header.as_ref()?.language)))
            .filter(|(_, language)| *language != 0)
            .map(|(subtable, language)| format!("{}, language {language}", subtable.describe()))
            .collect())
    },
};

pub(crate) const RESERVED_ZERO: Rule = Rule {
    id: "cmap/reserved-zero",
    source: cmap("Format 12: Segmented coverage"),
    requirement: Requirement::Defined,
    summary: "The reserved field of a subtable of format 8, 10, 12 or 13 is 0.",
    quote: "Reserved; set to 0",
    check: |font| {
        Ok(subtables(font)?
            .iter()
            .filter_map(|subtable| Some((subtable, subtable.header.as_ref()?.reserved?)))
            .filter(|(_, reserved)| *reserved != 0)
            .map(|(subtable, reserved)| format!("{}, reserved {reserved}", subtable.describe()))
            .collect())
    },
};

/// The fields of a format 4 subtable that the rules read.
struct Segments {
    search_range: u16,
    entry_selector: u16,
    range_shift: u16,
    ends: Vec<u16>,
    reserved_pad: u16,
    starts: Vec<u16>,
}

/// `None` is a subtable whose `segCountX2` is odd or 0: its arrays have no
/// place the specification gives.
fn segments(subtable: &Subtable<'_>) -> Result<Option<Segments>, ReadError> {
    let mut r = subtable.reader(6)?;
    let count_x2 = r.u16()?;
    if count_x2 == 0 || !count_x2.is_multiple_of(2) {
        return Ok(None);
    }
    let search_range = r.u16()?;
    let entry_selector = r.u16()?;
    let range_shift = r.u16()?;
    let array = |r: &mut FontReader<'_>| {
        (0..count_x2 / 2)
            .map(|_| r.u16())
            .collect::<Result<Vec<_>, _>>()
    };
    let ends = array(&mut r)?;
    let reserved_pad = r.u16()?;
    let starts = array(&mut r)?;
    Ok(Some(Segments {
        search_range,
        entry_selector,
        range_shift,
        ends,
        reserved_pad,
        starts,
    }))
}

/// What `check` finds in the segments of each format 4 subtable.
fn each_format_4(font: &Sfnt<'_>, check: fn(&Segments, &mut Vec<String>)) -> Checked {
    let mut failures = Vec::new();
    for subtable in &of_formats(font, &[4])? {
        let Some(segments) = segments(subtable).map_err(|_| truncated(subtable))? else {
            return Err(Outcome::Undecided(format!(
                "{}: segCountX2 is odd or 0",
                subtable.describe()
            )));
        };
        let mut found = Vec::new();
        check(&segments, &mut found);
        failures.extend(
            found
                .into_iter()
                .map(|failure| format!("{}: {failure}", subtable.describe())),
        );
    }
    Ok(failures)
}

pub(crate) const FORMAT_4_RESERVED_PAD: Rule = Rule {
    id: "cmap/format-4-reserved-pad",
    source: FORMAT_4,
    requirement: Requirement::Defined,
    summary: "The reservedPad field of a format 4 subtable is 0.",
    quote: "uint16 | reservedPad | Set to 0.",
    check: |font| {
        each_format_4(font, |segments, failures| {
            if segments.reserved_pad != 0 {
                failures.push(format!("reservedPad is {}", segments.reserved_pad));
            }
        })
    },
};

pub(crate) const FORMAT_4_LAST_SEGMENT: Rule = Rule {
    id: "cmap/format-4-last-segment",
    source: FORMAT_4,
    requirement: Requirement::Must,
    summary: "The last segment of a format 4 subtable must start and end at 0xFFFF.",
    quote: "the final startCode and endCode values must be 0xFFFF",
    check: |font| {
        each_format_4(font, |segments, failures| {
            let last = (segments.starts.last(), segments.ends.last());
            if let (Some(&start), Some(&end)) = last
                && (start, end) != (0xFFFF, 0xFFFF)
            {
                failures.push(format!("the last segment is 0x{start:04X} to 0x{end:04X}"));
            }
        })
    },
};

pub(crate) const FORMAT_4_SEARCH_FIELDS: Rule = Rule {
    id: "cmap/format-4-search-fields",
    source: FORMAT_4,
    requirement: Requirement::Defined,
    summary: "searchRange, entrySelector and rangeShift of a format 4 subtable are the values the segment count gives.",
    quote: "Maximum power of 2 less than or equal to segCount, times 2",
    check: |font| {
        each_format_4(font, |segments, failures| {
            let Ok(count) = u16::try_from(segments.ends.len()) else {
                return;
            };
            let Some(log) = count.checked_ilog2() else {
                return;
            };
            let search_range = 2u16 << log;
            let expected = [
                ("searchRange", segments.search_range, search_range),
                ("entrySelector", segments.entry_selector, log as u16),
                ("rangeShift", segments.range_shift, count * 2 - search_range),
            ];
            for (field, found, expected) in expected {
                if found != expected {
                    failures.push(format!(
                        "{field} is {found}, and {count} segments give {expected}"
                    ));
                }
            }
        })
    },
};

pub(crate) const FORMAT_4_SEGMENTS_SORTED: Rule = Rule {
    id: "cmap/format-4-segments-sorted",
    source: FORMAT_4,
    requirement: Requirement::Defined,
    summary: "The segments of a format 4 subtable are in order of increasing endCode.",
    quote: "The segments are sorted in order of increasing endCode values",
    check: |font| {
        each_format_4(font, |segments, failures| {
            failures.extend(
                segments
                    .ends
                    .windows(2)
                    .filter(|pair| pair[0] >= pair[1])
                    .map(|pair| {
                        format!("endCode 0x{:04X} comes before 0x{:04X}", pair[0], pair[1])
                    }),
            );
        })
    },
};

pub(crate) const GROUPS_SORTED: Rule = Rule {
    id: "cmap/groups-sorted",
    source: cmap("Format 12: Segmented coverage"),
    requirement: Requirement::Must,
    summary: "The groups of a format 8 or 12 subtable must be in order of increasing startCharCode and must not overlap.",
    quote: "A group’s endCharCode must be less than the startCharCode of the following group, if any.",
    check: |font| {
        each_subtable(font, &[8, 12], |subtable, failures| {
            let bitmap = if subtable.format() == Some(8) {
                8192
            } else {
                0
            };
            let mut r = subtable.reader(12 + bitmap)?;
            let count = r.u32()?;
            r.require_room(count as usize, 12)?;
            let mut previous: Option<u32> = None;
            for _ in 0..count {
                let start = r.u32()?;
                let end = r.u32()?;
                r.skip(4)?;
                if let Some(previous) = previous
                    && previous >= start
                {
                    failures.push(format!(
                        "a group that ends at 0x{previous:X} comes before one that starts at 0x{start:X}"
                    ));
                }
                previous = Some(end);
            }
            Ok(())
        })
    },
};

/// The selector and the offsets of the two tables of each VariationSelector
/// record.
fn selectors(subtable: &Subtable<'_>) -> Result<Vec<(u32, u32, u32)>, ReadError> {
    let mut r = subtable.reader(6)?;
    let count = r.u32()?;
    r.require_room(count as usize, 11)?;
    (0..count)
        .map(|_| Ok((r.u24()?, r.u32()?, r.u32()?)))
        .collect()
}

/// The first value of each entry of a UVS table and, for a Default UVS
/// table, its last; the offset is one a VariationSelector record gives, and
/// 0 is no table.
fn uvs_entries(
    subtable: &Subtable<'_>,
    offset: u32,
    default: bool,
) -> Result<Vec<(u32, u32)>, ReadError> {
    if offset == 0 {
        return Ok(Vec::new());
    }
    let mut r = subtable.reader(offset as usize)?;
    let count = r.u32()?;
    r.require_room(count as usize, if default { 4 } else { 5 })?;
    (0..count)
        .map(|_| {
            let first = r.u24()?;
            if default {
                Ok((first, first + u32::from(r.u8()?)))
            } else {
                r.skip(2)?;
                Ok((first, first))
            }
        })
        .collect()
}

/// What `check` finds in the entries of each UVS table of one kind.
fn each_uvs_table(
    subtable: &Subtable<'_>,
    default: bool,
    failures: &mut Vec<String>,
    check: fn(&[(u32, u32)]) -> Vec<String>,
) -> Result<(), ReadError> {
    for (selector, default_offset, non_default_offset) in selectors(subtable)? {
        let offset = if default {
            default_offset
        } else {
            non_default_offset
        };
        let entries = uvs_entries(subtable, offset, default)?;
        failures.extend(
            check(&entries)
                .into_iter()
                .map(|failure| format!("selector U+{selector:04X}: {failure}")),
        );
    }
    Ok(())
}

pub(crate) const VARIATION_SELECTORS_SORTED: Rule = Rule {
    id: "cmap/variation-selectors-sorted",
    source: FORMAT_14,
    requirement: Requirement::Defined,
    summary: "The VariationSelector records of a format 14 subtable are in order of increasing varSelector.",
    quote: "The VariationSelector records are sorted in increasing order of varSelector.",
    check: |font| {
        each_subtable(font, &[14], |subtable, failures| {
            failures.extend(
                selectors(subtable)?
                    .windows(2)
                    .filter(|pair| pair[0].0 > pair[1].0)
                    .map(|pair| format!("U+{:04X} comes before U+{:04X}", pair[0].0, pair[1].0)),
            );
            Ok(())
        })
    },
};

pub(crate) const VARIATION_SELECTORS_UNIQUE: Rule = Rule {
    id: "cmap/variation-selectors-unique",
    source: FORMAT_14,
    requirement: Requirement::Must,
    summary: "No two VariationSelector records of a format 14 subtable may have the same varSelector.",
    quote: "No two records may have the same varSelector value.",
    check: |font| {
        each_subtable(font, &[14], |subtable, failures| {
            let mut selectors: Vec<u32> = selectors(subtable)?.iter().map(|s| s.0).collect();
            selectors.sort_unstable();
            failures.extend(
                selectors
                    .windows(2)
                    .filter(|pair| pair[0] == pair[1])
                    .map(|pair| format!("U+{:04X} appears more than once", pair[0])),
            );
            Ok(())
        })
    },
};

pub(crate) const DEFAULT_UVS_RANGE_LIMIT: Rule = Rule {
    id: "cmap/default-uvs-range-limit",
    source: DEFAULT_UVS,
    requirement: Requirement::Must,
    summary: "A range of a Default UVS table must not end past 0xFFFFFF.",
    quote: "The sum (startUnicodeValue + additionalCount) must not exceed 0xFFFFFF.",
    check: |font| {
        each_subtable(font, &[14], |subtable, failures| {
            each_uvs_table(subtable, true, failures, |ranges| {
                ranges
                    .iter()
                    .filter(|(_, last)| *last > 0xFF_FFFF)
                    .map(|(first, last)| format!("a range from 0x{first:X} ends at 0x{last:X}"))
                    .collect()
            })
        })
    },
};

pub(crate) const DEFAULT_UVS_RANGES_SORTED: Rule = Rule {
    id: "cmap/default-uvs-ranges-sorted",
    source: DEFAULT_UVS,
    requirement: Requirement::Defined,
    summary: "The ranges of a Default UVS table are in order of increasing startUnicodeValue.",
    quote: "The Unicode Value Ranges are sorted in increasing order of startUnicodeValue.",
    check: |font| {
        each_subtable(font, &[14], |subtable, failures| {
            each_uvs_table(subtable, true, failures, |ranges| {
                ranges
                    .windows(2)
                    .filter(|pair| pair[0].0 > pair[1].0)
                    .map(|pair| format!("0x{:X} comes before 0x{:X}", pair[0].0, pair[1].0))
                    .collect()
            })
        })
    },
};

pub(crate) const DEFAULT_UVS_RANGES_OVERLAP: Rule = Rule {
    id: "cmap/default-uvs-ranges-overlap",
    source: DEFAULT_UVS,
    requirement: Requirement::Must,
    summary: "The ranges of a Default UVS table must not overlap.",
    quote: "The ranges must not overlap",
    check: |font| {
        each_subtable(font, &[14], |subtable, failures| {
            each_uvs_table(subtable, true, failures, |ranges| {
                ranges
                    .windows(2)
                    .filter(|pair| pair[0].0 <= pair[1].0 && pair[0].1 >= pair[1].0)
                    .map(|pair| {
                        format!(
                            "the range 0x{:X} to 0x{:X} holds 0x{:X}, where the next starts",
                            pair[0].0, pair[0].1, pair[1].0
                        )
                    })
                    .collect()
            })
        })
    },
};

pub(crate) const NON_DEFAULT_UVS_SORTED: Rule = Rule {
    id: "cmap/non-default-uvs-sorted",
    source: NON_DEFAULT_UVS,
    requirement: Requirement::Defined,
    summary: "The mappings of a Non-Default UVS table are in order of increasing unicodeValue.",
    quote: "The UVS Mappings are sorted in increasing order of unicodeValue.",
    check: |font| {
        each_subtable(font, &[14], |subtable, failures| {
            each_uvs_table(subtable, false, failures, |mappings| {
                mappings
                    .windows(2)
                    .filter(|pair| pair[0].0 > pair[1].0)
                    .map(|pair| format!("0x{:X} comes before 0x{:X}", pair[0].0, pair[1].0))
                    .collect()
            })
        })
    },
};

pub(crate) const NON_DEFAULT_UVS_UNIQUE: Rule = Rule {
    id: "cmap/non-default-uvs-unique",
    source: NON_DEFAULT_UVS,
    requirement: Requirement::Must,
    summary: "No two mappings of a Non-Default UVS table may have the same unicodeValue.",
    quote: "No two mappings in this table may have the same unicodeValue values.",
    check: |font| {
        each_subtable(font, &[14], |subtable, failures| {
            each_uvs_table(subtable, false, failures, |mappings| {
                let mut values: Vec<u32> = mappings.iter().map(|mapping| mapping.0).collect();
                values.sort_unstable();
                values
                    .windows(2)
                    .filter(|pair| pair[0] == pair[1])
                    .map(|pair| format!("0x{:X} appears more than once", pair[0]))
                    .collect()
            })
        })
    },
};
