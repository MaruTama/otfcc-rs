//! Rules of the `loca` chapter.
use crate::sfnt::{Sfnt, u16_at, u32_at};
use crate::{Document, Outcome, Requirement, Rule, Source};

const LOCA: Source = Source {
    document: Document::OpenType,
    chapter: "loca",
    section: "loca, Index to Location",
};

/// The offsets the table holds, as byte offsets into `glyf`, and how many
/// the font's glyphs call for.
pub(crate) fn offsets(font: &Sfnt<'_>) -> Result<(Vec<u32>, usize), Outcome> {
    let loca = font.need(b"loca", 0)?;
    let expected = usize::from(font.num_glyphs()?) + 1;
    let offsets = match u16_at(font.need(b"head", 54)?, 50) {
        0 => loca
            .chunks_exact(2)
            .map(|entry| 2 * u32::from(u16_at(entry, 0)))
            .collect(),
        1 => loca.chunks_exact(4).map(|entry| u32_at(entry, 0)).collect(),
        format => {
            return Err(Outcome::Undecided(format!("indexToLocFormat is {format}")));
        }
    };
    Ok((offsets, expected))
}

pub(crate) const OFFSETS_ASCENDING: Rule = Rule {
    id: "loca/offsets-ascending",
    source: LOCA,
    requirement: Requirement::Must,
    summary: "Offsets must be in ascending order.",
    quote: "Offsets must be in ascending order, with loca[n] <= loca[n+1].",
    check: |font| {
        let (offsets, expected) = offsets(font)?;
        Ok(offsets[..expected.min(offsets.len())]
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| pair[0] > pair[1])
            .map(|(glyph, pair)| {
                format!(
                    "loca[{glyph}] is {} and loca[{}] is {}",
                    pair[0],
                    glyph + 1,
                    pair[1]
                )
            })
            .collect())
    },
};

pub(crate) const LENGTH: Rule = Rule {
    id: "loca/length",
    source: LOCA,
    requirement: Requirement::Defined,
    summary: "The table holds one offset for each glyph and one more.",
    quote: "offsets[numGlyphs + 1]",
    check: |font| {
        let (offsets, expected) = offsets(font)?;
        Ok(if offsets.len() >= expected {
            Vec::new()
        } else {
            vec![format!(
                "the table holds {} offsets; the font's glyphs call for {expected}",
                offsets.len()
            )]
        })
    },
};

pub(crate) const OFFSETS_IN_GLYF: Rule = Rule {
    id: "loca/offsets-in-glyf",
    source: LOCA,
    requirement: Requirement::Defined,
    summary: "An offset names a place in the glyf table.",
    quote: "offsets to the locations of glyph descriptions in the 'glyf' table",
    check: |font| {
        let (offsets, expected) = offsets(font)?;
        let glyf = font.need(b"glyf", 0)?.len();
        Ok(offsets[..expected.min(offsets.len())]
            .iter()
            .enumerate()
            .filter(|&(_, &offset)| usize::try_from(offset).is_ok_and(|offset| offset > glyf))
            .map(|(glyph, offset)| format!("loca[{glyph}] is {offset}; 'glyf' is {glyf} bytes"))
            .collect())
    },
};
