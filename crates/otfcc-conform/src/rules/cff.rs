//! Rules about the inside of the `CFF ` table: Adobe's technical note 5176,
//! and what the OpenType specification's `CFF ` chapter adds to it.
use crate::cff::{
    CHARSET, CHARSTRING_TYPE, CHARSTRINGS, Cff, DictError, DictKind, ENCODING, Entry, FD_SELECT,
    Operator, PRIVATE, ROS, SYNTHETIC_BASE, has_reserved_nibble, operands, read_dict,
};
use crate::sfnt::Sfnt;
use crate::{Checked, Document, Outcome, Requirement, Rule, Source};
use otfcc_binary::{FontReader, ReadError};

/// The OpenType specification's chapter on the table.
const CHAPTER: Source = Source {
    document: Document::OpenType,
    chapter: "cff",
    section: "CFF, Compact Font Format (Version 1)",
};

const fn note(section: &'static str) -> Source {
    Source {
        document: Document::AdobeCff,
        chapter: "adobe:5176",
        section,
    }
}

pub(crate) const NAME_INDEX_ONE_FONT: Rule = Rule {
    id: "cff/name-index-one-font",
    source: CHAPTER,
    requirement: Requirement::Must,
    summary: "The Name INDEX in the 'CFF ' table must contain only one entry.",
    quote: "The Name INDEX in the 'CFF ' table must contain only one entry",
    check: |font| {
        let cff = Cff::of(font)?;
        match cff.indexes.first() {
            Some(names) if names.count == 1 => Ok(Vec::new()),
            Some(names) => Ok(vec![format!("the Name INDEX has {} entries", names.count)]),
            None => cff.checked(Vec::new()),
        }
    },
};

pub(crate) const CHARSTRING_TYPE_2: Rule = Rule {
    id: "cff/charstring-type",
    source: CHAPTER,
    requirement: Requirement::Must,
    summary: "The Top DICT must specify a CharstringType of 2, which is also the operator's default.",
    quote: "The CFF Top DICT must specify a CharstringType value of 2.",
    check: |font| {
        let top = Cff::of(font)?.top_dict()?;
        Ok(match top.get(&CHARSTRING_TYPE).map(Vec::as_slice) {
            None | Some([Some(2)]) => Vec::new(),
            Some(operands) => vec![format!("CharstringType has the operands {operands:?}")],
        })
    },
};

pub(crate) const NUM_GLYPHS_MATCHES_CHARSTRINGS: Rule = Rule {
    id: "cff/num-glyphs-matches-charstrings",
    source: CHAPTER,
    requirement: Requirement::Must,
    summary: "numGlyphs in the maxp table must be the number of entries in the CharStrings INDEX.",
    quote: "The numGlyphs field in the 'maxp' table must be the same as the number of entries in the CFF",
    check: |font| {
        let cff = Cff::of(font)?;
        let top = cff.top_dict()?;
        let glyphs = font.num_glyphs()?;
        let Some([Some(offset)]) = top.get(&CHARSTRINGS).map(Vec::as_slice) else {
            return Err(Outcome::Undecided(
                "the Top DICT has no CharStrings offset".to_owned(),
            ));
        };
        let Some(count) = cff.index_count_at(*offset) else {
            return Err(Outcome::Undecided(format!(
                "the CharStrings offset {offset} points outside 'CFF '"
            )));
        };
        Ok(if count == glyphs {
            Vec::new()
        } else {
            vec![format!(
                "the CharStrings INDEX has {count} entries and 'maxp' counts {glyphs} glyphs"
            )]
        })
    },
};

pub(crate) const OFFSIZE_RANGE: Rule = Rule {
    id: "cff/offsize-range",
    source: note("3 Data Types, Table 2"),
    requirement: Requirement::Defined,
    summary: "An OffSize field holds 1, 2, 3 or 4.",
    quote: "1-byte unsigned number specifies the size of an Offset field or fields",
    check: |font| {
        let cff = Cff::of(font)?;
        let fields = std::iter::once(("header".to_owned(), cff.off_size)).chain(
            cff.indexes
                .iter()
                .filter_map(|index| Some((format!("{} INDEX", index.name), index.off_size?))),
        );
        let failures: Vec<String> = fields
            .filter(|(_, off_size)| !(1..=4).contains(off_size))
            .map(|(place, off_size)| format!("offSize in the {place} is {off_size}"))
            .collect();
        cff.checked(failures)
    },
};

pub(crate) const INDEX_FIRST_OFFSET: Rule = Rule {
    id: "cff/index-first-offset",
    source: note("5 INDEX Data"),
    requirement: Requirement::Defined,
    summary: "The first element of an INDEX's offset array is always 1.",
    quote: "the first element of the offset array is always 1",
    check: |font| {
        let cff = Cff::of(font)?;
        let failures = cff
            .indexes
            .iter()
            .filter_map(|index| Some((index.name, *index.offsets.first()?)))
            .filter(|&(_, first)| first != 1)
            .map(|(name, first)| format!("the {name} INDEX's first offset is {first}"))
            .collect();
        cff.checked(failures)
    },
};

pub(crate) const INDEX_OFFSETS_ASCENDING: Rule = Rule {
    id: "cff/index-offsets-ascending",
    source: note("5 INDEX Data"),
    requirement: Requirement::Defined,
    summary: "An object's length is the next offset minus its own, so an INDEX's offsets never decrease.",
    quote: "subtracting its offset from the next offset in the offset array",
    check: |font| {
        let cff = Cff::of(font)?;
        let mut failures = Vec::new();
        for index in &cff.indexes {
            for (at, pair) in index.offsets.windows(2).enumerate() {
                if pair[0] > pair[1] {
                    failures.push(format!(
                        "in the {} INDEX, offset {} is {} and the next is {}",
                        index.name, at, pair[0], pair[1]
                    ));
                }
            }
        }
        cff.checked(failures)
    },
};

fn not_applicable(why: &str) -> Outcome {
    Outcome::NotApplicable(why.to_owned())
}

fn undecided(why: &str) -> Outcome {
    Outcome::Undecided(why.to_owned())
}

/// The number of charstrings the Top DICT `top` points to.
fn charstrings(cff: &Cff<'_>, top: &[Entry]) -> Result<u16, Outcome> {
    let Some(&[Some(offset)]) = operands(top, CHARSTRINGS) else {
        return Err(undecided("the Top DICT has no CharStrings offset"));
    };
    cff.index_count_at(offset).ok_or_else(|| {
        Outcome::Undecided(format!(
            "the CharStrings offset {offset} points outside 'CFF '"
        ))
    })
}

pub(crate) const FONT_NAME_CHARACTERS: Rule = Rule {
    id: "cff/font-name-characters",
    source: note("7 Name INDEX"),
    requirement: Requirement::Should,
    summary: "A font name should be at most 127 characters and hold none of [ ] ( ) { } < > / %, NUL, space, tab, carriage return, line feed and form feed.",
    quote: "font names should be no longer than 127 characters and should not contain any of the following ASCII characters:",
    check: |font| {
        let cff = Cff::of(font)?;
        let Some(names) = cff.indexes.first() else {
            return cff.checked(Vec::new());
        };
        Ok(cff
            .objects(names)
            .into_iter()
            .filter(|name| {
                name.len() > 127
                    || name
                        .iter()
                        .any(|byte| b"[](){}<>/%\0 \t\r\n\x0C".contains(byte))
            })
            .map(|name| format!("{:?}", String::from_utf8_lossy(name)))
            .collect())
    },
};

pub(crate) const DICT_RESERVED_BYTES: Rule = Rule {
    id: "cff/dict-reserved-bytes",
    source: note("4 DICT Data"),
    requirement: Requirement::Defined,
    summary: "A DICT holds none of the reserved bytes 22 to 27, 31 and 255 where an operator or an operand starts.",
    quote: "Byte values 22–27, 31, and 255 are reserved.",
    check: |font| {
        Ok(Cff::of(font)?
            .dicts()?
            .iter()
            .filter_map(|dict| match read_dict(dict.bytes) {
                Err(DictError::Reserved(byte)) => {
                    Some(format!("{} has the byte {byte}", dict.name))
                }
                _ => None,
            })
            .collect())
    },
};

pub(crate) const DICT_RESERVED_OPERATORS: Rule = Rule {
    id: "cff/dict-reserved-operators",
    source: note("Appendix H, CFF DICT Encoding"),
    requirement: Requirement::Defined,
    summary: "A DICT uses none of the reserved two-byte operators: 12 15, 12 16, 12 24 to 12 29, and 12 39 and up.",
    quote: "12 15 0c 0f -Reserved-",
    check: |font| {
        let mut failures = Vec::new();
        for dict in Cff::of(font)?.dicts()? {
            for ((_, second), _) in read_dict(dict.bytes).unwrap_or_default() {
                if let Some(second @ (15 | 16 | 24..=29 | 39..)) = second {
                    failures.push(format!("{} has the operator 12 {second}", dict.name));
                }
            }
        }
        Ok(failures)
    },
};

pub(crate) const REAL_NUMBER_RESERVED_NIBBLE: Rule = Rule {
    id: "cff/real-number-reserved-nibble",
    source: note("4 DICT Data"),
    requirement: Requirement::Defined,
    summary: "A real number operand of a DICT has no nibble of the reserved value 0xd.",
    quote: "d <reserved>",
    check: |font| {
        Ok(Cff::of(font)?
            .dicts()?
            .iter()
            .filter(|dict| has_reserved_nibble(dict.bytes))
            .map(|dict| format!("{} has a real number with the nibble 0xd", dict.name))
            .collect())
    },
};

pub(crate) const CID_NO_ENCODING: Rule = Rule {
    id: "cff/cid-no-encoding",
    source: note("12 Encodings"),
    requirement: Requirement::Defined,
    summary: "The Top DICT of a CID-keyed font has no Encoding operator.",
    quote: "except for CIDFonts which specify no encoding",
    check: |font| {
        let top = Cff::of(font)?.top_entries()?;
        if operands(&top, ROS).is_none() {
            return Err(not_applicable("the font is not CID-keyed"));
        }
        Ok(if operands(&top, ENCODING).is_some() {
            vec!["the Top DICT has both ROS and Encoding".to_owned()]
        } else {
            Vec::new()
        })
    },
};

/// Whether `operator`, when the Top DICT has it, is the first operator.
fn begins_with(font: &Sfnt<'_>, operator: Operator, name: &str) -> Checked {
    let top = Cff::of(font)?.top_entries()?;
    if operands(&top, operator).is_none() {
        return Err(Outcome::NotApplicable(format!(
            "the Top DICT has no {name} operator"
        )));
    }
    Ok(match top.first() {
        Some((first, _)) if *first != operator => {
            vec![format!("the Top DICT begins with the operator {first:?}")]
        }
        _ => Vec::new(),
    })
}

pub(crate) const CID_TOP_DICT_BEGINS_WITH_ROS: Rule = Rule {
    id: "cff/cid-top-dict-begins-with-ros",
    source: note("18 CID-keyed Fonts"),
    requirement: Requirement::Defined,
    summary: "The Top DICT of a CID-keyed font begins with the ROS operator.",
    quote: "The Top DICT begins with ROS operator",
    check: |font| begins_with(font, ROS, "ROS"),
};

pub(crate) const SYNTHETIC_BASE_FIRST: Rule = Rule {
    id: "cff/synthetic-base-first",
    source: note("17 Synthetic Fonts"),
    requirement: Requirement::Must,
    summary: "The Top DICT of a synthetic font must begin with the SyntheticBase operator.",
    quote: "The Top DICT must begin with a SyntheticBase operator.",
    check: |font| begins_with(font, SYNTHETIC_BASE, "SyntheticBase"),
};

pub(crate) const CHARSTRINGS_NOTDEF: Rule = Rule {
    id: "cff/charstrings-notdef",
    source: note("11 Glyph Organization"),
    requirement: Requirement::Must,
    summary: "A font must have a first glyph, .notdef.",
    quote: "must be present in all fonts",
    check: |font| {
        let cff = Cff::of(font)?;
        Ok(if charstrings(&cff, &cff.top_entries()?)? == 0 {
            vec!["the CharStrings INDEX is empty".to_owned()]
        } else {
            Vec::new()
        })
    },
};

/// The SIDs or CIDs a charset gives the glyphs after the first.
fn charset(mut r: FontReader<'_>, glyphs: u16) -> Result<Option<Vec<u32>>, ReadError> {
    let named = usize::from(glyphs).saturating_sub(1);
    let format = r.u8()?;
    let mut names = Vec::with_capacity(named);
    while names.len() < named {
        let first = u32::from(r.u16()?);
        let left = match format {
            0 => 0,
            1 => u32::from(r.u8()?),
            2 => u32::from(r.u16()?),
            _ => return Ok(None),
        };
        names.extend((first..=first + left).take(named - names.len()));
    }
    Ok(Some(names))
}

pub(crate) const CHARSET_UNIQUE: Rule = Rule {
    id: "cff/charset-unique",
    source: note("11 Glyph Organization"),
    requirement: Requirement::Must,
    summary: "A charset must not give two glyphs the same SID or CID.",
    quote: "(In CFF these names are actually SIDs or CIDs, which must be unique.)",
    check: |font| {
        let cff = Cff::of(font)?;
        let top = cff.top_entries()?;
        let offset = match operands(&top, CHARSET) {
            Some(&[Some(offset)]) if offset > 2 => offset,
            _ => return Err(not_applicable("the font uses a predefined charset")),
        };
        let glyphs = charstrings(&cff, &top)?;
        let reader = cff
            .reader_at(offset)
            .ok_or_else(|| undecided("the charset offset points outside 'CFF '"))?;
        let mut names = match charset(reader, glyphs) {
            Ok(Some(names)) => names,
            Ok(None) => {
                return Err(undecided(
                    "the charset has a format the note does not define",
                ));
            }
            Err(_) => return Err(undecided("'CFF ' ends inside the charset")),
        };
        // The first glyph is .notdef: SID or CID 0.
        names.push(0);
        names.sort_unstable();
        let mut repeated: Vec<u32> = names
            .windows(2)
            .filter(|pair| pair[0] == pair[1])
            .map(|pair| pair[0])
            .collect();
        repeated.dedup();
        Ok(repeated
            .into_iter()
            .map(|name| format!("{name} names more than one glyph"))
            .collect())
    },
};

pub(crate) const CID_CHARSET_NOT_PREDEFINED: Rule = Rule {
    id: "cff/cid-charset-not-predefined",
    source: note("13 Charsets"),
    requirement: Requirement::Must,
    summary: "A CID-keyed font must not use a predefined charset.",
    quote: "CID fonts must not use predefined charsets.",
    check: |font| {
        let top = Cff::of(font)?.top_entries()?;
        if operands(&top, ROS).is_none() {
            return Err(not_applicable("the font is not CID-keyed"));
        }
        Ok(match operands(&top, CHARSET) {
            None => vec!["the Top DICT has no charset operator, which means charset 0".to_owned()],
            Some(&[Some(id @ 0..=2)]) => vec![format!("the charset operand is {id}")],
            Some(_) => Vec::new(),
        })
    },
};

pub(crate) const PRIVATE_DICT_REQUIRED: Rule = Rule {
    id: "cff/private-dict-required",
    source: note("15 Private DICT Data"),
    requirement: Requirement::Must,
    summary: "A font must have a Private DICT: one in the Top DICT, or one in each Font DICT of a CID-keyed font.",
    quote: "A Private DICT is required, but may be specified as having a length of 0 if there are no non-default values to be stored.",
    check: |font| {
        let cff = Cff::of(font)?;
        let top = cff.top_entries()?;
        if operands(&top, ROS).is_none() {
            return Ok(if operands(&top, PRIVATE).is_some() {
                Vec::new()
            } else {
                vec!["the Top DICT has no Private operator".to_owned()]
            });
        }
        let font_dicts = cff
            .font_dicts(&top)
            .ok_or_else(|| undecided("the Font DICT INDEX could not be read"))?;
        Ok(font_dicts
            .iter()
            .enumerate()
            .filter(|(_, dict)| {
                read_dict(dict).is_ok_and(|entries| operands(&entries, PRIVATE).is_none())
            })
            .map(|(i, _)| format!("Font DICT {i} has no Private operator"))
            .collect())
    },
};

pub(crate) const BLUES_ORDER: Rule = Rule {
    id: "cff/blues-order",
    source: note("15 Private DICT Data"),
    requirement: Requirement::Must,
    summary: "In a Private DICT, OtherBlues must come after BlueValues, and FamilyOtherBlues after FamilyBlues.",
    quote: "The OtherBlues and FamilyOtherBlues operators must occur",
    check: |font| {
        let mut failures = Vec::new();
        for dict in Cff::of(font)?.dicts()? {
            if dict.kind != DictKind::Private {
                continue;
            }
            let entries = read_dict(dict.bytes).unwrap_or_default();
            let at = |operator: u8| {
                entries
                    .iter()
                    .position(|(found, _)| *found == (operator, None))
            };
            for (other, base, names) in [
                (7, 6, "OtherBlues comes before BlueValues"),
                (9, 8, "FamilyOtherBlues comes before FamilyBlues"),
            ] {
                if let Some(other) = at(other)
                    && at(base).is_none_or(|base| base > other)
                {
                    failures.push(format!("{}: {names}, or without it", dict.name));
                }
            }
        }
        Ok(failures)
    },
};

/// The ranges of a format 3 FDSelect: the first glyph of each, and the
/// sentinel.
struct Ranges {
    firsts: Vec<u16>,
    sentinel: u16,
}

fn fd_select(font: &Sfnt<'_>) -> Result<(Ranges, u16), Outcome> {
    let cff = Cff::of(font)?;
    let top = cff.top_entries()?;
    let Some(&[Some(offset)]) = operands(&top, FD_SELECT) else {
        return Err(not_applicable("the Top DICT has no FDSelect operator"));
    };
    let mut r = cff
        .reader_at(offset)
        .ok_or_else(|| undecided("the FDSelect offset points outside 'CFF '"))?;
    let mut ranges = || -> Result<Option<Ranges>, ReadError> {
        if r.u8()? != 3 {
            return Ok(None);
        }
        let count = r.u16()?;
        let firsts = (0..count)
            .map(|_| {
                let first = r.u16()?;
                r.skip(1)?;
                Ok(first)
            })
            .collect::<Result<_, ReadError>>()?;
        Ok(Some(Ranges {
            firsts,
            sentinel: r.u16()?,
        }))
    };
    match ranges() {
        Ok(Some(ranges)) => Ok((ranges, charstrings(&cff, &top)?)),
        Ok(None) => Err(not_applicable("FDSelect is not of format 3")),
        Err(_) => Err(undecided("'CFF ' ends inside FDSelect")),
    }
}

pub(crate) const FDSELECT_FIRST_RANGE: Rule = Rule {
    id: "cff/fdselect-first-range",
    source: note("19 FDSelect"),
    requirement: Requirement::Must,
    summary: "The first range of a format 3 FDSelect must start at glyph 0.",
    quote: "The first range must have a ‘first’ GID of 0.",
    check: |font| {
        let (ranges, _) = fd_select(font)?;
        Ok(match ranges.firsts.first() {
            Some(&first) if first != 0 => vec![format!("the first range starts at glyph {first}")],
            _ => Vec::new(),
        })
    },
};

pub(crate) const FDSELECT_RANGES_INCREASING: Rule = Rule {
    id: "cff/fdselect-ranges-increasing",
    source: note("19 FDSelect"),
    requirement: Requirement::Defined,
    summary: "The ranges of a format 3 FDSelect are in order of increasing first glyph.",
    quote: "elements of the Range3 array are ordered by increasing",
    check: |font| {
        let (ranges, _) = fd_select(font)?;
        Ok(ranges
            .firsts
            .windows(2)
            .filter(|pair| pair[0] >= pair[1])
            .map(|pair| {
                format!(
                    "a range from glyph {} comes before one from {}",
                    pair[0], pair[1]
                )
            })
            .collect())
    },
};

pub(crate) const FDSELECT_SENTINEL: Rule = Rule {
    id: "cff/fdselect-sentinel",
    source: note("19 FDSelect"),
    requirement: Requirement::Defined,
    summary: "The sentinel of a format 3 FDSelect is the number of glyphs.",
    quote: "The sentinel GID is set equal to the number of glyphs in the font.",
    check: |font| {
        let (ranges, glyphs) = fd_select(font)?;
        Ok(if ranges.sentinel == glyphs {
            Vec::new()
        } else {
            vec![format!(
                "the sentinel is {}, and the CharStrings INDEX has {glyphs} entries",
                ranges.sentinel
            )]
        })
    },
};
