//! Rules of the `hhea`, `hmtx` and `maxp` chapters.
use crate::sfnt::{u16_at, u32_at};
use crate::{Document, Requirement, Rule, Source};

const HHEA: Source = Source {
    document: Document::OpenType,
    chapter: "hhea",
    section: "hhea, Horizontal Header Table",
};

/// The length of the `hhea` table.
const HHEA_LEN: usize = 36;

pub(crate) const HHEA_VERSION: Rule = Rule {
    id: "hhea/version",
    source: HHEA,
    requirement: Requirement::Defined,
    summary: "majorVersion is 1 and minorVersion is 0.",
    quote: "Major version number of the horizontal header table — set to 1.",
    check: |font| {
        let hhea = font.need(b"hhea", HHEA_LEN)?;
        let (major, minor) = (u16_at(hhea, 0), u16_at(hhea, 2));
        Ok(if (major, minor) == (1, 0) {
            Vec::new()
        } else {
            vec![format!("the version is {major}.{minor}")]
        })
    },
};

pub(crate) const HHEA_RESERVED_ZERO: Rule = Rule {
    id: "hhea/reserved-zero",
    source: HHEA,
    requirement: Requirement::Must,
    summary: "The four reserved fields must be 0.",
    quote: "All reserved areas must be set to 0.",
    check: |font| {
        let hhea = font.need(b"hhea", HHEA_LEN)?;
        Ok((24..32)
            .step_by(2)
            .filter(|&at| u16_at(hhea, at) != 0)
            .map(|at| format!("the reserved field at offset {at} is {}", u16_at(hhea, at)))
            .collect())
    },
};

pub(crate) const METRIC_DATA_FORMAT: Rule = Rule {
    id: "hhea/metric-data-format",
    source: HHEA,
    requirement: Requirement::Defined,
    summary: "metricDataFormat is 0.",
    quote: "metricDataFormat | 0 for current format.",
    check: |font| {
        let format = u16_at(font.need(b"hhea", HHEA_LEN)?, 32);
        Ok(if format == 0 {
            Vec::new()
        } else {
            vec![format!("metricDataFormat is {format}")]
        })
    },
};

pub(crate) const HMTX_LENGTH: Rule = Rule {
    id: "hmtx/length",
    source: Source {
        document: Document::OpenType,
        chapter: "hmtx",
        section: "hmtx, Horizontal Metrics Table",
    },
    requirement: Requirement::Defined,
    summary: "The table holds numberOfHMetrics records and a left side bearing for each glyph after them.",
    quote: "leftSideBearings[numGlyphs - numberOfHMetrics]",
    check: |font| {
        let metrics = usize::from(u16_at(font.need(b"hhea", HHEA_LEN)?, 34));
        let glyphs = usize::from(font.num_glyphs()?);
        let hmtx = font.need(b"hmtx", 0)?;
        if metrics > glyphs {
            return Ok(vec![format!(
                "numberOfHMetrics is {metrics} in a font of {glyphs} glyphs"
            )]);
        }
        let needed = 4 * metrics + 2 * (glyphs - metrics);
        Ok(if hmtx.len() >= needed {
            Vec::new()
        } else {
            vec![format!(
                "the table is {} bytes; {metrics} records and {} side bearings take {needed}",
                hmtx.len(),
                glyphs - metrics
            )]
        })
    },
};

pub(crate) const MAXP_VERSION_MATCHES_OUTLINES: Rule = Rule {
    id: "maxp/version-matches-outlines",
    source: Source {
        document: Document::OpenType,
        chapter: "maxp",
        section: "maxp, Maximum Profile",
    },
    requirement: Requirement::Must,
    summary: "A font with CFF or CFF2 outlines must use version 0.5 of maxp, and a font with TrueType outlines version 1.0.",
    quote: "Fonts with CFF or CFF2 outlines must use Version 0.5 of this table",
    check: |font| {
        let version = u32_at(font.need(b"maxp", 6)?, 0);
        let (outlines, expected) = if font.has(b"CFF ") || font.has(b"CFF2") {
            ("CFF", 0x0000_5000)
        } else if font.has(b"glyf") {
            ("TrueType", 0x0001_0000)
        } else {
            return Ok(Vec::new());
        };
        Ok(if version == expected {
            Vec::new()
        } else {
            vec![format!(
                "the version is 0x{version:08X} in a font with {outlines} outlines"
            )]
        })
    },
};
