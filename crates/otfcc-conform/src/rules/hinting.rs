//! Rules of the `gasp` and `cvt` chapters.
use crate::sfnt::{Sfnt, u16_at};
use crate::{Document, Outcome, Requirement, Rule, Source};

const GASP: Source = Source {
    document: Document::OpenType,
    chapter: "gasp",
    section: "'gasp' Table Formats",
};

/// The version of the table, and the rangeMaxPPEM and rangeGaspBehavior of
/// each of its records.
fn ranges(font: &Sfnt<'_>) -> Result<(u16, Vec<(u16, u16)>), Outcome> {
    let gasp = font.need(b"gasp", 4)?;
    let count = usize::from(u16_at(gasp, 2));
    if gasp.len() < 4 + 4 * count {
        return Err(Outcome::Undecided(format!(
            "'gasp' is {} bytes, and its {count} records take {}",
            gasp.len(),
            4 + 4 * count
        )));
    }
    let records = (0..count)
        .map(|index| (u16_at(gasp, 4 + 4 * index), u16_at(gasp, 6 + 4 * index)))
        .collect();
    Ok((u16_at(gasp, 0), records))
}

/// The records whose rangeGaspBehavior has a bit of `mask`.
fn flagged(records: &[(u16, u16)], mask: u16) -> Vec<String> {
    records
        .iter()
        .enumerate()
        .filter(|(_, record)| record.1 & mask != 0)
        .map(|(index, record)| format!("record {index} has the behavior 0x{:04X}", record.1))
        .collect()
}

pub(crate) const GASP_VERSION: Rule = Rule {
    id: "gasp/version",
    source: GASP,
    requirement: Requirement::Defined,
    summary: "The version is 0 or 1.",
    quote: "Version number (0 or 1—set to 1 in new fonts)",
    check: |font| {
        let version = u16_at(font.need(b"gasp", 4)?, 0);
        Ok(if version <= 1 {
            Vec::new()
        } else {
            vec![format!("the version is {version}")]
        })
    },
};

pub(crate) const GASP_LENGTH: Rule = Rule {
    id: "gasp/length",
    source: GASP,
    requirement: Requirement::Defined,
    summary: "The table holds numRanges records.",
    quote: "numRanges | Number of records to follow",
    check: |font| {
        let gasp = font.need(b"gasp", 4)?;
        let needed = 4 + 4 * usize::from(u16_at(gasp, 2));
        Ok(if gasp.len() >= needed {
            Vec::new()
        } else {
            vec![format!(
                "the table is {} bytes, and its records take {needed}",
                gasp.len()
            )]
        })
    },
};

pub(crate) const GASP_RANGES_SORTED: Rule = Rule {
    id: "gasp/ranges-sorted",
    source: GASP,
    requirement: Requirement::Must,
    summary: "The records must be in order of increasing rangeMaxPPEM.",
    quote: "The records in the gaspRange[] array must be sorted in order of increasing rangeMaxPPEM value.",
    check: |font| {
        let (_, records) = ranges(font)?;
        Ok(records
            .windows(2)
            .filter(|pair| pair[0].0 >= pair[1].0)
            .map(|pair| {
                format!(
                    "a record of {} ppem comes before one of {}",
                    pair[0].0, pair[1].0
                )
            })
            .collect())
    },
};

pub(crate) const GASP_LAST_RANGE_SENTINEL: Rule = Rule {
    id: "gasp/last-range-sentinel",
    source: GASP,
    requirement: Requirement::Should,
    summary: "The rangeMaxPPEM of the last record should be 0xFFFF.",
    quote: "The last record should use 0xFFFF as a sentinel value for rangeMaxPPEM",
    check: |font| {
        let (_, records) = ranges(font)?;
        let Some(&(last, _)) = records.last() else {
            return Err(Outcome::NotApplicable("'gasp' has no record".to_owned()));
        };
        Ok(if last == 0xFFFF {
            Vec::new()
        } else {
            vec![format!("the last record is of {last} ppem")]
        })
    },
};

pub(crate) const GASP_BEHAVIOR_RESERVED: Rule = Rule {
    id: "gasp/behavior-reserved",
    source: GASP,
    requirement: Requirement::Defined,
    summary: "Bits 4 to 15 of rangeGaspBehavior are reserved and set to 0.",
    quote: "Reserved flags — set to 0",
    check: |font| Ok(flagged(&ranges(font)?.1, 0xFFF0)),
};

pub(crate) const GASP_VERSION_1_FLAGS: Rule = Rule {
    id: "gasp/version-1-flags",
    source: GASP,
    requirement: Requirement::Defined,
    summary: "A version 0 table sets neither of the two flags version 1 added.",
    quote: "Only supported in version 1",
    check: |font| {
        let (version, records) = ranges(font)?;
        if version != 0 {
            return Err(Outcome::NotApplicable(
                "the 'gasp' table is not version 0".to_owned(),
            ));
        }
        Ok(flagged(&records, 0x000C))
    },
};

pub(crate) const CVT_LENGTH: Rule = Rule {
    id: "cvt/length",
    source: Source {
        document: Document::OpenType,
        chapter: "cvt",
        section: "cvt, Control Value Table",
    },
    requirement: Requirement::Must,
    summary: "The length of the table must be a multiple of 2.",
    quote: "The length of the table must be an integral number of FWORD units.",
    check: |font| {
        let length = font.need(b"cvt ", 0)?.len();
        Ok(if length.is_multiple_of(2) {
            Vec::new()
        } else {
            vec![format!("the table is {length} bytes")]
        })
    },
};
