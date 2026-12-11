//! Rules about the inside of the `CFF ` table: Adobe's technical note 5176,
//! and what the OpenType specification's `CFF ` chapter adds to it.
use crate::cff::{CHARSTRING_TYPE, CHARSTRINGS, Cff};
use crate::{Document, Outcome, Requirement, Rule, Source};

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
