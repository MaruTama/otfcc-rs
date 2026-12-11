//! Rules about the inside of the `CFF ` table: Adobe's technical note 5176,
//! and what the OpenType specification's `CFF ` chapter adds to it.
use crate::cff::Cff;
use crate::{Document, Outcome, Requirement, Rule, Source};

pub(crate) const NAME_INDEX_ONE_FONT: Rule = Rule {
    id: "cff/name-index-one-font",
    source: Source {
        document: Document::OpenType,
        section: "CFF, Compact Font Format (Version 1)",
    },
    requirement: Requirement::Must,
    summary: "The Name INDEX in the 'CFF ' table must contain only one entry.",
    check: |font| {
        let cff = match Cff::of(font) {
            Ok(cff) => cff,
            Err(outcome) => return outcome,
        };
        match cff.indexes.first() {
            Some(names) if names.count == 1 => Outcome::Pass,
            Some(names) => {
                Outcome::Fail(vec![format!("the Name INDEX has {} entries", names.count)])
            }
            None => cff.outcome(Vec::new()),
        }
    },
};

pub(crate) const OFFSIZE_RANGE: Rule = Rule {
    id: "cff/offsize-range",
    source: Source {
        document: Document::AdobeCff,
        section: "3 Data Types, Table 2",
    },
    requirement: Requirement::Defined,
    summary: "An OffSize field holds 1, 2, 3 or 4.",
    check: |font| {
        let cff = match Cff::of(font) {
            Ok(cff) => cff,
            Err(outcome) => return outcome,
        };
        let fields = std::iter::once(("header".to_owned(), cff.off_size)).chain(
            cff.indexes
                .iter()
                .filter_map(|index| Some((format!("{} INDEX", index.name), index.off_size?))),
        );
        let failures: Vec<String> = fields
            .filter(|(_, off_size)| !(1..=4).contains(off_size))
            .map(|(place, off_size)| format!("offSize in the {place} is {off_size}"))
            .collect();
        if failures.is_empty() {
            cff.outcome(failures)
        } else {
            Outcome::Fail(failures)
        }
    },
};

pub(crate) const INDEX_FIRST_OFFSET: Rule = Rule {
    id: "cff/index-first-offset",
    source: Source {
        document: Document::AdobeCff,
        section: "5 INDEX Data",
    },
    requirement: Requirement::Defined,
    summary: "The first element of an INDEX's offset array is always 1.",
    check: |font| {
        let cff = match Cff::of(font) {
            Ok(cff) => cff,
            Err(outcome) => return outcome,
        };
        let failures = cff
            .indexes
            .iter()
            .filter_map(|index| Some((index.name, *index.offsets.first()?)))
            .filter(|&(_, first)| first != 1)
            .map(|(name, first)| format!("the {name} INDEX's first offset is {first}"))
            .collect();
        cff.outcome(failures)
    },
};

pub(crate) const INDEX_OFFSETS_ASCENDING: Rule = Rule {
    id: "cff/index-offsets-ascending",
    source: Source {
        document: Document::AdobeCff,
        section: "5 INDEX Data",
    },
    requirement: Requirement::Defined,
    summary: "An object's length is the next offset minus its own, so an INDEX's offsets never decrease.",
    check: |font| {
        let cff = match Cff::of(font) {
            Ok(cff) => cff,
            Err(outcome) => return outcome,
        };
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
        cff.outcome(failures)
    },
};
