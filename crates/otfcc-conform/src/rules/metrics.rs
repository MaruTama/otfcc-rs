//! Rules of the `hhea`, `hmtx` and `maxp` chapters.
use crate::rules::{glyf, loca};
use crate::sfnt::{Sfnt, u16_at, u32_at};
use crate::{Document, Outcome, Requirement, Rule, Source};

const HHEA: Source = Source {
    document: Document::OpenType,
    chapter: "hhea",
    section: "hhea, Horizontal Header Table",
};

/// The length of the `hhea` table, and of `vhea`.
pub(crate) const HHEA_LEN: usize = 36;

/// The advance width and the left side bearing 'hmtx' gives each glyph.
fn horizontal(font: &Sfnt<'_>) -> Result<Vec<(u16, i16)>, Outcome> {
    long_metrics(font, b"hhea", b"hmtx")
}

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

/// The advance and the side bearing that the metrics table `metrics_tag`
/// gives each glyph; `header_tag` is the table that counts its long
/// metrics, 'hhea' or 'vhea'.
pub(crate) fn long_metrics(
    font: &Sfnt<'_>,
    header_tag: &[u8; 4],
    metrics_tag: &[u8; 4],
) -> Result<Vec<(u16, i16)>, Outcome> {
    let metrics = usize::from(u16_at(font.need(header_tag, HHEA_LEN)?, 34));
    let glyphs = usize::from(font.num_glyphs()?);
    let hmtx = font.need(metrics_tag, 0)?;
    if metrics == 0 || metrics > glyphs || hmtx.len() < 2 * (metrics + glyphs) {
        return Err(Outcome::Undecided(format!(
            "'{}' does not hold the metrics of every glyph",
            String::from_utf8_lossy(metrics_tag)
        )));
    }
    Ok((0..glyphs)
        .map(|glyph| {
            let (advance, lsb) = if glyph < metrics {
                (4 * glyph, 4 * glyph + 2)
            } else {
                (4 * (metrics - 1), 2 * (metrics + glyph))
            };
            (u16_at(hmtx, advance), u16_at(hmtx, lsb).cast_signed())
        })
        .collect())
}

/// The advance width of a glyph, its left side bearing, and the width of
/// the bounding box in its header.
type Extent = (i32, i32, i32);

/// The extent of each glyph that has contours.
fn extents(font: &Sfnt<'_>) -> Result<Vec<Extent>, Outcome> {
    let boxes = glyf::boxes(font)?;
    let horizontal = horizontal(font)?;
    if boxes.is_empty() {
        return Err(Outcome::NotApplicable("no glyph has contours".to_owned()));
    }
    Ok(boxes
        .iter()
        .filter_map(|&(glyph, bounds)| {
            let &(advance, lsb) = horizontal.get(glyph)?;
            Some((
                i32::from(advance),
                i32::from(lsb),
                i32::from(bounds[2]) - i32::from(bounds[0]),
            ))
        })
        .collect())
}

/// Whether the field of 'hhea' at `at` is what `of` gives from the glyphs
/// that have contours.
fn derived(
    font: &Sfnt<'_>,
    name: &str,
    at: usize,
    of: fn(&[Extent]) -> Option<i32>,
) -> Result<Vec<String>, Outcome> {
    let found = i32::from(u16_at(font.need(b"hhea", HHEA_LEN)?, at).cast_signed());
    let expected = of(&extents(font)?);
    Ok(if expected == Some(found) {
        Vec::new()
    } else {
        vec![format!(
            "{name} is {found}, and the glyphs give {}",
            expected.map_or_else(|| "nothing".to_owned(), |value| value.to_string())
        )]
    })
}

pub(crate) const ADVANCE_WIDTH_MAX: Rule = Rule {
    id: "hhea/advance-width-max",
    source: HHEA,
    requirement: Requirement::Defined,
    summary: "advanceWidthMax is the largest advance width of 'hmtx'.",
    quote: "Maximum advance width value in 'hmtx' table.",
    check: |font| {
        let found = u16_at(font.need(b"hhea", HHEA_LEN)?, 10);
        let largest = horizontal(font)?
            .iter()
            .map(|&(advance, _)| advance)
            .max()
            .unwrap_or(0);
        Ok(if found == largest {
            Vec::new()
        } else {
            vec![format!(
                "advanceWidthMax is {found}, and the largest advance width is {largest}"
            )]
        })
    },
};

pub(crate) const MIN_LEFT_SIDE_BEARING: Rule = Rule {
    id: "hhea/min-left-side-bearing",
    source: HHEA,
    requirement: Requirement::Defined,
    summary: "minLeftSideBearing is the smallest left side bearing of the glyphs that have contours.",
    quote: "Minimum left sidebearing value in 'hmtx' table for glyphs with contours (empty glyphs should be ignored).",
    check: |font| {
        derived(font, "minLeftSideBearing", 12, |glyphs| {
            glyphs.iter().map(|&(_, lsb, _)| lsb).min()
        })
    },
};

pub(crate) const MIN_RIGHT_SIDE_BEARING: Rule = Rule {
    id: "hhea/min-right-side-bearing",
    source: HHEA,
    requirement: Requirement::Defined,
    summary: "minRightSideBearing is the smallest of the advance width less the left side bearing and the width of the bounding box, over the glyphs that have contours.",
    quote: "calculated as min(aw - (lsb + xMax - xMin)) for glyphs with contours (empty glyphs should be ignored).",
    check: |font| {
        derived(font, "minRightSideBearing", 14, |glyphs| {
            glyphs
                .iter()
                .map(|&(advance, lsb, width)| advance - (lsb + width))
                .min()
        })
    },
};

pub(crate) const X_MAX_EXTENT: Rule = Rule {
    id: "hhea/x-max-extent",
    source: HHEA,
    requirement: Requirement::Defined,
    summary: "xMaxExtent is the largest of the left side bearing plus the width of the bounding box, over the glyphs that have contours.",
    quote: "Max(lsb + (xMax - xMin)).",
    check: |font| {
        derived(font, "xMaxExtent", 16, |glyphs| {
            glyphs.iter().map(|&(_, lsb, width)| lsb + width).max()
        })
    },
};

const HMTX: Source = Source {
    document: Document::OpenType,
    chapter: "hmtx",
    section: "hmtx, Horizontal Metrics Table",
};

pub(crate) const HMTX_LENGTH: Rule = Rule {
    id: "hmtx/length",
    source: HMTX,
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

/// For each glyph the tables describe, its left side bearing and, when the
/// glyph has a description in `glyf`, the `xMin` of that description.
fn bearings(font: &Sfnt<'_>) -> Result<Vec<(usize, i16, Option<i16>)>, Outcome> {
    let (offsets, _) = loca::offsets(font)?;
    let glyf = font.need(b"glyf", 0)?;
    let hmtx = font.need(b"hmtx", 0)?;
    let metrics = usize::from(u16_at(font.need(b"hhea", HHEA_LEN)?, 34));
    let signed = |table: &[u8], at: usize| Some(u16_at(table.get(at..at + 2)?, 0).cast_signed());
    Ok(offsets
        .windows(2)
        .take(usize::from(font.num_glyphs()?))
        .enumerate()
        .filter_map(|(glyph, range)| {
            let lsb = if glyph < metrics {
                4 * glyph + 2
            } else {
                4 * metrics + 2 * (glyph - metrics)
            };
            let x_min = match usize::try_from(range[0]) {
                Ok(start) if range[1] > range[0] => Some(signed(glyf, start.checked_add(2)?)?),
                _ => None,
            };
            Some((glyph, signed(hmtx, lsb)?, x_min))
        })
        .collect())
}

pub(crate) const LSB_EQUALS_X_MIN: Rule = Rule {
    id: "hmtx/lsb-equals-x-min",
    source: Source {
        document: Document::OpenType,
        chapter: "head",
        section: "head, Font Header Table",
    },
    requirement: Requirement::Must,
    summary: "If bit 1 of the head flags is set, each glyph's left side bearing must equal its xMin.",
    quote: "the xMin and left sidebearing for each glyph must be equal",
    check: |font| {
        if u16_at(font.need(b"head", 54)?, 16) & 2 == 0 {
            return Err(Outcome::NotApplicable(
                "bit 1 of the 'head' flags is clear".to_owned(),
            ));
        }
        Ok(bearings(font)?
            .into_iter()
            .filter_map(|(glyph, lsb, x_min)| Some((glyph, lsb, x_min?)))
            .filter(|(_, lsb, x_min)| lsb != x_min)
            .map(|(glyph, lsb, x_min)| {
                format!("glyph {glyph} has a left side bearing of {lsb} and an xMin of {x_min}")
            })
            .collect())
    },
};

pub(crate) const EMPTY_GLYPH_LSB_ZERO: Rule = Rule {
    id: "hmtx/empty-glyph-lsb-zero",
    source: HMTX,
    requirement: Requirement::Should,
    summary: "The left side bearing of a glyph with no contours should be zero.",
    quote: "The left side bearing indicated in the 'hmtx' table for such glyphs should be zero.",
    check: |font| {
        Ok(bearings(font)?
            .into_iter()
            .filter(|&(_, lsb, x_min)| x_min.is_none() && lsb != 0)
            .map(|(glyph, lsb, _)| {
                format!("glyph {glyph} is empty and has a left side bearing of {lsb}")
            })
            .collect())
    },
};
