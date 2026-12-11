//! Rules of the `post` chapter.
use crate::sfnt::{Sfnt, u16_at, u32_at};
use crate::{Document, Outcome, Requirement, Rule, Source};
use otfcc_binary::FontReader;

const fn post(section: &'static str) -> Source {
    Source {
        document: Document::OpenType,
        chapter: "post",
        section,
    }
}

/// The length of the header every version has.
const HEADER: usize = 32;
const VERSION_2: u32 = 0x0002_0000;
const VERSION_2_5: u32 = 0x0002_5000;
const VERSION_3: u32 = 0x0003_0000;

/// The version 2.0 table, or the outcome of a rule about it for a table of
/// another version.
fn version_2<'a>(font: &Sfnt<'a>) -> Result<&'a [u8], Outcome> {
    let table = font.need(b"post", HEADER)?;
    if u32_at(table, 0) != VERSION_2 {
        return Err(Outcome::NotApplicable(
            "the 'post' table is not version 2.0".to_owned(),
        ));
    }
    font.need(b"post", HEADER + 2)
}

pub(crate) const VERSION: Rule = Rule {
    id: "post/version",
    source: post("Header"),
    requirement: Requirement::Defined,
    summary: "The version is 1.0, 2.0, 2.5 or 3.0.",
    quote: "0x00030000 for version 3.0",
    check: |font| {
        let version = u32_at(font.need(b"post", HEADER)?, 0);
        Ok(
            if [0x0001_0000, VERSION_2, VERSION_2_5, VERSION_3].contains(&version) {
                Vec::new()
            } else {
                vec![format!("the version is 0x{version:08X}")]
            },
        )
    },
};

pub(crate) const VERSION_DEPRECATED: Rule = Rule {
    id: "post/version-deprecated",
    source: post("Version 2.5"),
    requirement: Requirement::Should,
    summary: "Version 2.5 of the post table is deprecated.",
    quote: "Version 2.5 of the 'post' table is deprecated.",
    check: |font| {
        let version = u32_at(font.need(b"post", HEADER)?, 0);
        Ok(if version == VERSION_2_5 {
            vec!["the version is 2.5".to_owned()]
        } else {
            Vec::new()
        })
    },
};

pub(crate) const VERSION_WITH_CFF: Rule = Rule {
    id: "post/version-with-cff",
    source: post("post, PostScript Table"),
    requirement: Requirement::Must,
    summary: "A font with CFF version 1 outlines must use a version 3.0 post table.",
    quote: "OpenType fonts with CFF version 1 outline data must only use a version 3.0 'post' table.",
    check: |font| {
        if !font.has(b"CFF ") {
            return Err(Outcome::NotApplicable(
                "the font has no 'CFF ' table".to_owned(),
            ));
        }
        let version = u32_at(font.need(b"post", HEADER)?, 0);
        Ok(if version == VERSION_3 {
            Vec::new()
        } else {
            vec![format!("the version is 0x{version:08X}")]
        })
    },
};

pub(crate) const NUM_GLYPHS_MATCHES_MAXP: Rule = Rule {
    id: "post/num-glyphs-matches-maxp",
    source: post("Version 2.0"),
    requirement: Requirement::Should,
    summary: "numGlyphs of a version 2.0 post table should be the same as numGlyphs in the maxp table.",
    quote: "this should be the same as numGlyphs in 'maxp' table",
    check: |font| {
        let named = u16_at(version_2(font)?, HEADER);
        let glyphs = font.num_glyphs()?;
        Ok(if named == glyphs {
            Vec::new()
        } else {
            vec![format!("'post' counts {named} glyphs and 'maxp' {glyphs}")]
        })
    },
};

pub(crate) const GLYPH_NAME_LENGTH: Rule = Rule {
    id: "post/glyph-name-length",
    source: post("Version 2.0"),
    requirement: Requirement::Must,
    summary: "A glyph name must be no longer than 63 characters.",
    quote: "Names must be no longer than 63 characters",
    check: |font| {
        let table = version_2(font)?;
        let truncated = |_| Outcome::Undecided("'post' ends inside its glyph names".to_owned());
        let mut strings = FontReader::new(table)
            .at(HEADER + 2 + 2 * usize::from(u16_at(table, HEADER)))
            .map_err(truncated)?;
        let mut failures = Vec::new();
        while strings.remaining() > 0 {
            let length = strings.u8().map_err(truncated)?;
            let name = strings.bytes(usize::from(length)).map_err(truncated)?;
            if length > 63 {
                failures.push(format!(
                    "the name '{}' is {length} characters",
                    name.escape_ascii()
                ));
            }
        }
        Ok(failures)
    },
};
