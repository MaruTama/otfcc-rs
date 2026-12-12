//! Rules of the `maxp` chapter about the fields that follow from the
//! glyphs.
use crate::rules::glyf::{self, Profile};
use crate::sfnt::{Sfnt, u16_at};
use crate::{Checked, Document, Requirement, Rule, Source};

const MAXP: Source = Source {
    document: Document::OpenType,
    chapter: "maxp",
    section: "maxp, Maximum Profile",
};

/// The length of version 1.0 of the table.
const LEN: usize = 32;

/// Whether the field `name` at `at` is what `of` takes from the glyphs.
fn field(font: &Sfnt<'_>, name: &str, at: usize, of: fn(&Profile) -> usize) -> Checked {
    let largest = of(&glyf::profile(font)?);
    let stated = usize::from(u16_at(font.need(b"maxp", LEN)?, at));
    Ok(if stated == largest {
        Vec::new()
    } else {
        vec![format!("{name} is {stated}, and the glyphs give {largest}")]
    })
}

pub(crate) const MAX_POINTS: Rule = Rule {
    id: "maxp/max-points",
    source: MAXP,
    requirement: Requirement::Defined,
    summary: "maxPoints is the most points a glyph that is not composite has.",
    quote: "Maximum points in a non-composite glyph.",
    check: |font| field(font, "maxPoints", 6, |profile| profile.points),
};

pub(crate) const MAX_CONTOURS: Rule = Rule {
    id: "maxp/max-contours",
    source: MAXP,
    requirement: Requirement::Defined,
    summary: "maxContours is the most contours a glyph that is not composite has.",
    quote: "Maximum contours in a non-composite glyph.",
    check: |font| field(font, "maxContours", 8, |profile| profile.contours),
};

pub(crate) const MAX_COMPOSITE_POINTS: Rule = Rule {
    id: "maxp/max-composite-points",
    source: MAXP,
    requirement: Requirement::Defined,
    summary: "maxCompositePoints is the most points a composite glyph has with its components in place.",
    quote: "Maximum points in a composite glyph.",
    check: |font| {
        field(font, "maxCompositePoints", 10, |profile| {
            profile.composite_points
        })
    },
};

pub(crate) const MAX_COMPOSITE_CONTOURS: Rule = Rule {
    id: "maxp/max-composite-contours",
    source: MAXP,
    requirement: Requirement::Defined,
    summary: "maxCompositeContours is the most contours a composite glyph has with its components in place.",
    quote: "Maximum contours in a composite glyph.",
    check: |font| {
        field(font, "maxCompositeContours", 12, |profile| {
            profile.composite_contours
        })
    },
};

pub(crate) const MAX_SIZE_OF_INSTRUCTIONS: Rule = Rule {
    id: "maxp/max-size-of-instructions",
    source: MAXP,
    requirement: Requirement::Defined,
    summary: "maxSizeOfInstructions is no less than the most bytes of instructions a glyph has.",
    quote: "Maximum byte count for glyph instructions.",
    check: |font| {
        // Font compilers, otfcc among them, raise the field to cover the
        // 'fpgm' and 'prep' programs, and a rasterizer only needs it to be
        // large enough: a larger value is not reported.
        let largest = glyf::profile(font)?.instructions;
        let stated = usize::from(u16_at(font.need(b"maxp", LEN)?, 26));
        Ok(if stated >= largest {
            Vec::new()
        } else {
            vec![format!(
                "maxSizeOfInstructions is {stated}, and a glyph has {largest} bytes of instructions"
            )]
        })
    },
};

pub(crate) const MAX_COMPONENT_ELEMENTS: Rule = Rule {
    id: "maxp/max-component-elements",
    source: MAXP,
    requirement: Requirement::Defined,
    summary: "maxComponentElements is the most components a composite glyph names.",
    quote: "Maximum number of components referenced at “top level” for any composite glyph.",
    check: |font| {
        field(font, "maxComponentElements", 28, |profile| {
            profile.component_elements
        })
    },
};
