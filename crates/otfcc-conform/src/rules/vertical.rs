//! Rules of the `vhea` and `vmtx` chapters.
use crate::rules::glyf;
use crate::rules::metrics::{HHEA_LEN as LEN, long_metrics};
use crate::sfnt::{Sfnt, u16_at, u32_at};
use crate::{Checked, Document, Outcome, Requirement, Rule, Source};

const fn vhea(section: &'static str) -> Source {
    Source {
        document: Document::OpenType,
        chapter: "vhea",
        section,
    }
}

const fn vmtx(section: &'static str) -> Source {
    Source {
        document: Document::OpenType,
        chapter: "vmtx",
        section,
    }
}

const FORMATS: Source = vhea("Table formats");

fn when(broken: bool, message: String) -> Vec<String> {
    if broken { vec![message] } else { Vec::new() }
}

pub(crate) const VERSION: Rule = Rule {
    id: "vhea/version",
    source: FORMATS,
    requirement: Requirement::Defined,
    summary: "The version is 1.0 or 1.1.",
    quote: "There are two versions of the 'vhea' table, 1.0 and 1.1.",
    check: |font| {
        let version = u32_at(font.need(b"vhea", LEN)?, 0);
        Ok(when(
            !matches!(version, 0x0001_0000 | 0x0001_1000),
            format!("the version is 0x{version:08X}"),
        ))
    },
};

pub(crate) const LINE_GAP_RESERVED: Rule = Rule {
    id: "vhea/line-gap-reserved",
    source: FORMATS,
    requirement: Requirement::Defined,
    summary: "lineGap of a version 1.0 table is reserved and set to 0.",
    quote: "lineGap | Reserved; set to 0",
    check: |font| {
        let vhea = font.need(b"vhea", LEN)?;
        if u32_at(vhea, 0) != 0x0001_0000 {
            return Err(Outcome::NotApplicable(
                "the 'vhea' table is not version 1.0".to_owned(),
            ));
        }
        let gap = u16_at(vhea, 8).cast_signed();
        Ok(when(gap != 0, format!("lineGap is {gap}")))
    },
};

pub(crate) const RESERVED_ZERO: Rule = Rule {
    id: "vhea/reserved-zero",
    source: FORMATS,
    requirement: Requirement::Defined,
    summary: "The four reserved fields are 0.",
    quote: "reserved | Set to 0.",
    check: |font| {
        let vhea = font.need(b"vhea", LEN)?;
        Ok((24..32)
            .step_by(2)
            .filter(|&at| u16_at(vhea, at) != 0)
            .map(|at| format!("the reserved field at offset {at} is {}", u16_at(vhea, at)))
            .collect())
    },
};

pub(crate) const METRIC_DATA_FORMAT: Rule = Rule {
    id: "vhea/metric-data-format",
    source: FORMATS,
    requirement: Requirement::Defined,
    summary: "metricDataFormat is 0.",
    quote: "metricDataFormat | Set to 0.",
    check: |font| {
        let format = u16_at(font.need(b"vhea", LEN)?, 32);
        Ok(when(format != 0, format!("metricDataFormat is {format}")))
    },
};

/// The advance height of a glyph, its top side bearing, and the height of
/// the bounding box in its header.
type Extent = (i32, i32, i32);

/// The extent of each glyph that has contours.
fn extents(font: &Sfnt<'_>) -> Result<Vec<Extent>, Outcome> {
    let metrics = long_metrics(font, b"vhea", b"vmtx")?;
    let boxes = glyf::boxes(font)?;
    if boxes.is_empty() {
        return Err(Outcome::NotApplicable("no glyph has contours".to_owned()));
    }
    Ok(boxes
        .iter()
        .filter_map(|&(glyph, bounds)| {
            let &(advance, tsb) = metrics.get(glyph)?;
            Some((
                i32::from(advance),
                i32::from(tsb),
                i32::from(bounds[3]) - i32::from(bounds[1]),
            ))
        })
        .collect())
}

/// Whether the field `name` of 'vhea' at `at` is what `of` gives from the
/// glyphs that have contours.
fn derived(font: &Sfnt<'_>, name: &str, at: usize, of: fn(&[Extent]) -> Option<i32>) -> Checked {
    let found = i32::from(u16_at(font.need(b"vhea", LEN)?, at).cast_signed());
    let expected = of(&extents(font)?);
    Ok(when(
        expected != Some(found),
        format!(
            "{name} is {found}, and the glyphs give {}",
            expected.map_or_else(|| "nothing".to_owned(), |value| value.to_string())
        ),
    ))
}

pub(crate) const ADVANCE_HEIGHT_MAX: Rule = Rule {
    id: "vhea/advance-height-max",
    source: FORMATS,
    requirement: Requirement::Must,
    summary: "advanceHeightMax must be the largest advance height of 'vmtx'.",
    quote: "The maximum advance height measurement in font design units found in the font.",
    check: |font| {
        let found = u16_at(font.need(b"vhea", LEN)?, 10);
        let largest = long_metrics(font, b"vhea", b"vmtx")?
            .iter()
            .map(|&(advance, _)| advance)
            .max()
            .unwrap_or(0);
        Ok(when(
            found != largest,
            format!("advanceHeightMax is {found}, and the largest advance height is {largest}"),
        ))
    },
};

pub(crate) const MIN_TOP_SIDE_BEARING: Rule = Rule {
    id: "vhea/min-top-side-bearing",
    source: FORMATS,
    requirement: Requirement::Must,
    summary: "minTopSideBearing must be the smallest top side bearing of 'vmtx', over every glyph or over the glyphs that have contours.",
    quote: "The minimum top sidebearing measurement found in the font, in font design units.",
    check: |font| {
        let found = u16_at(font.need(b"vhea", LEN)?, 12).cast_signed();
        let metrics = long_metrics(font, b"vhea", b"vmtx")?;
        // The chapter does not say whether an empty glyph counts, as the
        // 'hhea' chapter does for its fields.
        let of_all = metrics.iter().map(|&(_, tsb)| tsb).min();
        let with_contours = match glyf::boxes(font) {
            Ok(boxes) => boxes
                .iter()
                .filter_map(|&(glyph, _)| Some(metrics.get(glyph)?.1))
                .min(),
            Err(_) => None,
        };
        Ok(when(
            Some(found) != of_all && Some(found) != with_contours,
            format!(
                "minTopSideBearing is {found}; the smallest is {} over every glyph{}",
                of_all.unwrap_or(0),
                with_contours.map_or_else(String::new, |least| format!(
                    ", and {least} over the glyphs that have contours"
                ))
            ),
        ))
    },
};

pub(crate) const MIN_BOTTOM_SIDE_BEARING: Rule = Rule {
    id: "vhea/min-bottom-side-bearing",
    source: FORMATS,
    requirement: Requirement::Must,
    summary: "minBottomSideBearing must be the smallest of the advance height less the top side bearing and the height of the bounding box, over the glyphs that have contours.",
    quote: "The minimum bottom sidebearing measurement found in the font, in font design units.",
    check: |font| {
        derived(font, "minBottomSideBearing", 14, |glyphs| {
            glyphs
                .iter()
                .map(|&(advance, tsb, height)| advance - (tsb + height))
                .min()
        })
    },
};

pub(crate) const Y_MAX_EXTENT: Rule = Rule {
    id: "vhea/y-max-extent",
    source: FORMATS,
    requirement: Requirement::Defined,
    summary: "yMaxExtent is the largest of the top side bearing plus the height of the bounding box, over the glyphs that have contours.",
    quote: "Defined as yMaxExtent = max(tsb + (yMax - yMin)).",
    check: |font| {
        derived(font, "yMaxExtent", 16, |glyphs| {
            glyphs.iter().map(|&(_, tsb, height)| tsb + height).max()
        })
    },
};

pub(crate) const VMTX_REQUIRES_VHEA: Rule = Rule {
    id: "vmtx/requires-vhea",
    source: vmtx("Overview"),
    requirement: Requirement::Must,
    summary: "A font has both 'vhea' and 'vmtx', or neither.",
    quote: "vertical fonts require both a vertical header table ('vhea') and the vertical metrics table.",
    check: |font| match (font.has(b"vhea"), font.has(b"vmtx")) {
        (false, false) => Err(Outcome::NotApplicable(
            "the font has no vertical metrics".to_owned(),
        )),
        (true, true) => Ok(Vec::new()),
        (true, false) => Ok(vec!["the font has 'vhea' and no 'vmtx'".to_owned()]),
        (false, true) => Ok(vec!["the font has 'vmtx' and no 'vhea'".to_owned()]),
    },
};

pub(crate) const VMTX_ONE_ENTRY_REQUIRED: Rule = Rule {
    id: "vmtx/one-entry-required",
    source: vmtx("Table formats"),
    requirement: Requirement::Must,
    summary: "The vMetrics array has at least one entry.",
    quote: "only one entry need be in the first array, but that one entry is required.",
    check: |font| {
        font.need(b"vmtx", 0)?;
        let metrics = u16_at(font.need(b"vhea", LEN)?, 34);
        Ok(when(metrics == 0, "numOfLongVerMetrics is 0".to_owned()))
    },
};

pub(crate) const VMTX_LENGTH: Rule = Rule {
    id: "vmtx/length",
    source: vmtx("Table formats"),
    requirement: Requirement::Must,
    summary: "The table holds numOfLongVerMetrics entries and a top side bearing for each glyph after them.",
    quote: "does require that the number of glyphs included in the two arrays equals the total number of glyphs in the font.",
    check: |font| {
        let vmtx = font.need(b"vmtx", 0)?;
        let metrics = usize::from(u16_at(font.need(b"vhea", LEN)?, 34));
        let glyphs = usize::from(font.num_glyphs()?);
        if metrics > glyphs {
            return Ok(vec![format!(
                "numOfLongVerMetrics is {metrics} in a font of {glyphs} glyphs"
            )]);
        }
        let needed = 4 * metrics + 2 * (glyphs - metrics);
        Ok(when(
            vmtx.len() < needed,
            format!(
                "the table is {} bytes; {metrics} entries and {} side bearings take {needed}",
                vmtx.len(),
                glyphs - metrics
            ),
        ))
    },
};
