//! Rules of the `head` chapter.
use crate::rules::glyf;
use crate::sfnt::{u16_at, u32_at};
use crate::{Document, Outcome, Requirement, Rule, Source};

const HEAD: Source = Source {
    document: Document::OpenType,
    chapter: "head",
    section: "head, Font Header Table",
};

/// The length of the table.
const LEN: usize = 54;
const FLAGS: usize = 16;
const MAC_STYLE: usize = 44;
/// Where `fsSelection` starts in the `OS/2` table.
const FS_SELECTION: usize = 62;

/// `message` when `broken`.
fn when(broken: bool, message: String) -> Vec<String> {
    if broken { vec![message] } else { Vec::new() }
}

pub(crate) const VERSION: Rule = Rule {
    id: "head/version",
    source: HEAD,
    requirement: Requirement::Defined,
    summary: "majorVersion is 1 and minorVersion is 0.",
    quote: "Major version number of the font header table — set to 1.",
    check: |font| {
        let head = font.need(b"head", LEN)?;
        let (major, minor) = (u16_at(head, 0), u16_at(head, 2));
        Ok(when(
            (major, minor) != (1, 0),
            format!("the version is {major}.{minor}"),
        ))
    },
};

pub(crate) const MAGIC_NUMBER: Rule = Rule {
    id: "head/magic-number",
    source: HEAD,
    requirement: Requirement::Defined,
    summary: "magicNumber is 0x5F0F3CF5.",
    quote: "Set to 0x5F0F3CF5.",
    check: |font| {
        let magic = u32_at(font.need(b"head", LEN)?, 12);
        Ok(when(
            magic != 0x5F0F_3CF5,
            format!("magicNumber is 0x{magic:08X}"),
        ))
    },
};

pub(crate) const BOUNDING_BOX: Rule = Rule {
    id: "head/bounding-box",
    source: HEAD,
    requirement: Requirement::Should,
    summary: "xMin, yMin, xMax and yMax should be the bounding box of the glyphs that have contours.",
    quote: "The bounding box values should be computed using only glyphs that have contours.",
    check: |font| {
        let head = font.need(b"head", LEN)?;
        let boxes = glyf::boxes(font)?;
        let side = |at: usize| boxes.iter().map(move |(_, bounds)| bounds[at]);
        let (Some(x_min), Some(y_min), Some(x_max), Some(y_max)) =
            (side(0).min(), side(1).min(), side(2).max(), side(3).max())
        else {
            return Err(Outcome::NotApplicable("no glyph has contours".to_owned()));
        };
        let glyphs = [x_min, y_min, x_max, y_max];
        let found = [36, 38, 40, 42].map(|at| u16_at(head, at).cast_signed());
        Ok(when(
            found != glyphs,
            format!("'head' has {found:?}, and the glyphs give {glyphs:?}"),
        ))
    },
};

pub(crate) const FLAGS_RESERVED: Rule = Rule {
    id: "head/flags-reserved",
    source: HEAD,
    requirement: Requirement::Defined,
    summary: "Bit 15 of flags is reserved and set to 0.",
    quote: "Bit 15: Reserved, set to 0.",
    check: |font| {
        let flags = u16_at(font.need(b"head", LEN)?, FLAGS);
        Ok(when(flags & 0x8000 != 0, format!("flags is 0x{flags:04X}")))
    },
};

pub(crate) const FLAGS_UNUSED: Rule = Rule {
    id: "head/flags-unused",
    source: HEAD,
    requirement: Requirement::Should,
    summary: "Bits 5 to 10 of flags are not used in OpenType and should be clear.",
    quote: "These bits are not used in OpenType and should always be cleared.",
    check: |font| {
        let flags = u16_at(font.need(b"head", LEN)?, FLAGS);
        Ok((5..=10)
            .filter(|bit| flags & 1 << bit != 0)
            .map(|bit| format!("bit {bit} of flags is set"))
            .collect())
    },
};

pub(crate) const UNITS_PER_EM: Rule = Rule {
    id: "head/units-per-em",
    source: HEAD,
    requirement: Requirement::Defined,
    summary: "unitsPerEm is a value from 16 to 16384.",
    quote: "Set to a value from 16 to 16384.",
    check: |font| {
        let units = u16_at(font.need(b"head", LEN)?, 18);
        Ok(when(
            !(16..=16384).contains(&units),
            format!("unitsPerEm is {units}"),
        ))
    },
};

pub(crate) const MAC_STYLE_RESERVED: Rule = Rule {
    id: "head/mac-style-reserved",
    source: HEAD,
    requirement: Requirement::Defined,
    summary: "Bits 7 to 15 of macStyle are reserved and set to 0.",
    quote: "Reserved (set to 0).",
    check: |font| {
        let style = u16_at(font.need(b"head", LEN)?, MAC_STYLE);
        Ok(when(
            style & 0xFF80 != 0,
            format!("macStyle is 0x{style:04X}"),
        ))
    },
};

pub(crate) const MAC_STYLE_AGREES: Rule = Rule {
    id: "head/mac-style-agrees",
    source: HEAD,
    requirement: Requirement::Must,
    summary: "The bold and italic bits of macStyle must agree with those of fsSelection in the OS/2 table.",
    quote: "The macStyle bits must agree with the fsSelection bits in the OS/2 table.",
    check: |font| {
        let style = u16_at(font.need(b"head", LEN)?, MAC_STYLE);
        let selection = u16_at(font.need(b"OS/2", FS_SELECTION + 2)?, FS_SELECTION);
        // macStyle bit 0 is bold and bit 1 italic; fsSelection has italic
        // in bit 0 and bold in bit 5.
        let pairs = [("bold", 0, 5), ("italic", 1, 0)];
        Ok(pairs
            .iter()
            .filter(|&&(_, mac, fs)| (style >> mac & 1) != (selection >> fs & 1))
            .map(|&(what, mac, fs)| {
                format!(
                    "{what} is {} in macStyle and {} in fsSelection",
                    style >> mac & 1,
                    selection >> fs & 1
                )
            })
            .collect())
    },
};

pub(crate) const INDEX_TO_LOC_FORMAT: Rule = Rule {
    id: "head/index-to-loc-format",
    source: HEAD,
    requirement: Requirement::Defined,
    summary: "indexToLocFormat is 0 or 1.",
    quote: "0 for short offsets (Offset16), 1 for long (Offset32).",
    check: |font| {
        let format = u16_at(font.need(b"head", LEN)?, 50);
        Ok(when(format > 1, format!("indexToLocFormat is {format}")))
    },
};

pub(crate) const GLYPH_DATA_FORMAT: Rule = Rule {
    id: "head/glyph-data-format",
    source: HEAD,
    requirement: Requirement::Defined,
    summary: "glyphDataFormat is 0.",
    quote: "glyphDataFormat | 0 for current format.",
    check: |font| {
        let format = u16_at(font.need(b"head", LEN)?, 52);
        Ok(when(format != 0, format!("glyphDataFormat is {format}")))
    },
};

pub(crate) const FONT_DIRECTION_HINT: Rule = Rule {
    id: "head/font-direction-hint",
    source: HEAD,
    requirement: Requirement::Should,
    summary: "fontDirectionHint is deprecated and set to 2.",
    quote: "Deprecated (Set to 2).",
    check: |font| {
        let hint = u16_at(font.need(b"head", LEN)?, 48).cast_signed();
        Ok(when(hint != 2, format!("fontDirectionHint is {hint}")))
    },
};

pub(crate) const VARIABLE_LSB_FLAG: Rule = Rule {
    id: "head/variable-lsb-flag",
    source: HEAD,
    requirement: Requirement::Must,
    summary: "In a variable font with TrueType outlines, bit 1 of flags must be set.",
    quote: "In a variable font with TrueType outlines, the left side bearing for each glyph must equal xMin, and bit 1 in the flags field must be set.",
    check: |font| {
        if !(font.has(b"fvar") && font.has(b"glyf")) {
            return Err(Outcome::NotApplicable(
                "the font is not a variable font with TrueType outlines".to_owned(),
            ));
        }
        let flags = u16_at(font.need(b"head", LEN)?, FLAGS);
        Ok(when(flags & 2 == 0, format!("flags is 0x{flags:04X}")))
    },
};
