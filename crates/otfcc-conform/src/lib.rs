//! Checks a font file against rules of the OpenType specification.
//!
//! Every [`Rule`] cites the text it comes from and says how binding that text
//! is. [`check`] takes the bytes of a font and returns one [`RuleResult`] per
//! rule in [`RULES`].
//!
//! The crate reads the bytes itself, through [`otfcc_binary::FontReader`],
//! and shares no table parser with `otfcc_rust`: a checker built on the
//! reader it checks would agree with that reader's mistakes.
#![forbid(unsafe_code)]

mod rules;
mod sfnt;

pub use sfnt::ContainerError;
use sfnt::Sfnt;

/// How binding the cited text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// The specification says "must".
    Must,
    /// The specification says "should".
    Should,
    /// The specification defines how the value is computed.
    Defined,
}

/// One rule of the specification.
#[derive(Debug)]
pub struct Rule {
    /// A stable name, `table/what`.
    pub id: &'static str,
    /// Where the rule is written.
    pub source: &'static str,
    pub requirement: Requirement,
    /// The rule, in one sentence.
    pub summary: &'static str,
    check: fn(&Sfnt<'_>) -> Outcome,
}

/// What a rule found in one font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    /// The font breaks the rule: one message for each place it does.
    Fail(Vec<String>),
    /// The rule says nothing about this font, and why.
    NotApplicable(&'static str),
    /// The font is too damaged where the rule looks to say either way.
    Undecided(String),
}

/// The outcome of one rule.
#[derive(Debug)]
pub struct RuleResult {
    pub rule: &'static Rule,
    pub outcome: Outcome,
}

/// Every rule [`check`] applies, in the order it reports them.
pub static RULES: &[Rule] = &[
    rules::sfnt::TABLE_RECORDS_SORTED,
    rules::sfnt::TABLE_TAGS_UNIQUE,
    rules::sfnt::TABLE_IN_FILE,
    rules::sfnt::TABLE_ALIGNMENT,
    rules::sfnt::PADDING_ZERO,
    rules::sfnt::SEARCH_FIELDS,
    rules::sfnt::TABLE_CHECKSUM,
    rules::sfnt::CHECKSUM_ADJUSTMENT,
    rules::cmap::ENCODING_RECORDS_SORTED,
];

/// Applies every rule in [`RULES`] to the font in `data`.
///
/// # Errors
///
/// Returns an error when `data` is not a single font the rules can look at:
/// a collection, a WOFF file, or a file too short to hold its table
/// directory.
pub fn check(data: &[u8]) -> Result<Vec<RuleResult>, ContainerError> {
    let font = Sfnt::parse(data)?;
    Ok(RULES
        .iter()
        .map(|rule| RuleResult {
            rule,
            outcome: (rule.check)(&font),
        })
        .collect())
}
