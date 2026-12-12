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

mod cff;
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

/// A document that says what a font file holds.
///
/// The OpenType specification leaves the inside of some tables to other
/// documents: the `CFF ` table is "structured according to" Adobe's
/// technical note 5176. A rule belongs to the document whose text it
/// states, whichever table it reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Document {
    /// The OpenType specification.
    OpenType,
    /// Adobe Technical Note #5176, "The Compact Font Format Specification".
    AdobeCff,
}

impl Document {
    /// The name the command line knows the document by.
    pub fn name(self) -> &'static str {
        match self {
            Self::OpenType => "opentype",
            Self::AdobeCff => "adobe-5176",
        }
    }

    /// The document's title.
    pub fn title(self) -> &'static str {
        match self {
            Self::OpenType => "OpenType specification",
            Self::AdobeCff => "Adobe Technical Note #5176",
        }
    }
}

/// Where a rule is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub document: Document,
    /// The chapter, by the name `fetch_spec.py` fetches it under: `otff`,
    /// `cmap`, `adobe:5176`.
    pub chapter: &'static str,
    /// The section, as the document titles it.
    pub section: &'static str,
}

/// What a rule's check returns: a message for each place the font breaks
/// the rule, or the outcome when the check could not be made.
type Checked = Result<Vec<String>, Outcome>;

/// One rule of a specification.
#[derive(Debug)]
pub struct Rule {
    /// A stable name, `structure/what`.
    pub id: &'static str,
    pub source: Source,
    pub requirement: Requirement,
    /// The rule, in one sentence.
    pub summary: &'static str,
    /// Words of the document that state the rule, as the document has them.
    /// `scripts/conform-coverage.py` looks for them in the chapter.
    pub quote: &'static str,
    check: fn(&Sfnt<'_>) -> Checked,
}

/// What a rule found in one font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    /// The font breaks the rule: one message for each place it does.
    Fail(Vec<String>),
    /// The rule says nothing about this font, and why.
    NotApplicable(String),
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
    rules::sfnt::VERSION,
    rules::sfnt::TAG_BYTES,
    rules::sfnt::TAG_PADDING,
    rules::sfnt::REQUIRED_TABLES,
    rules::sfnt::TABLE_RECORDS_SORTED,
    rules::sfnt::TABLE_TAGS_UNIQUE,
    rules::sfnt::TABLE_IN_FILE,
    rules::sfnt::TABLE_ALIGNMENT,
    rules::sfnt::TABLES_OVERLAP,
    rules::sfnt::STAT_IN_VARIABLE_FONT,
    rules::sfnt::PADDING_ZERO,
    rules::sfnt::SEARCH_FIELDS,
    rules::sfnt::TABLE_CHECKSUM,
    rules::sfnt::CHECKSUM_ADJUSTMENT,
    rules::head::VERSION,
    rules::head::MAGIC_NUMBER,
    rules::head::FLAGS_RESERVED,
    rules::head::FLAGS_UNUSED,
    rules::head::UNITS_PER_EM,
    rules::head::MAC_STYLE_RESERVED,
    rules::head::MAC_STYLE_AGREES,
    rules::head::INDEX_TO_LOC_FORMAT,
    rules::head::GLYPH_DATA_FORMAT,
    rules::head::FONT_DIRECTION_HINT,
    rules::head::BOUNDING_BOX,
    rules::head::VARIABLE_LSB_FLAG,
    rules::metrics::HHEA_VERSION,
    rules::metrics::HHEA_RESERVED_ZERO,
    rules::metrics::METRIC_DATA_FORMAT,
    rules::metrics::ADVANCE_WIDTH_MAX,
    rules::metrics::MIN_LEFT_SIDE_BEARING,
    rules::metrics::MIN_RIGHT_SIDE_BEARING,
    rules::metrics::X_MAX_EXTENT,
    rules::metrics::HMTX_LENGTH,
    rules::metrics::LSB_EQUALS_X_MIN,
    rules::metrics::EMPTY_GLYPH_LSB_ZERO,
    rules::metrics::MAXP_VERSION_MATCHES_OUTLINES,
    rules::maxp::MAX_POINTS,
    rules::maxp::MAX_CONTOURS,
    rules::maxp::MAX_COMPOSITE_POINTS,
    rules::maxp::MAX_COMPOSITE_CONTOURS,
    rules::maxp::MAX_SIZE_OF_INSTRUCTIONS,
    rules::maxp::MAX_COMPONENT_ELEMENTS,
    rules::vertical::VERSION,
    rules::vertical::LINE_GAP_RESERVED,
    rules::vertical::RESERVED_ZERO,
    rules::vertical::METRIC_DATA_FORMAT,
    rules::vertical::ADVANCE_HEIGHT_MAX,
    rules::vertical::MIN_TOP_SIDE_BEARING,
    rules::vertical::MIN_BOTTOM_SIDE_BEARING,
    rules::vertical::Y_MAX_EXTENT,
    rules::vertical::VMTX_REQUIRES_VHEA,
    rules::vertical::VMTX_ONE_ENTRY_REQUIRED,
    rules::vertical::VMTX_LENGTH,
    rules::loca::OFFSETS_ASCENDING,
    rules::loca::LENGTH,
    rules::loca::OFFSETS_IN_GLYF,
    rules::glyf::REQUIRES_LOCA,
    rules::glyf::DESCRIPTION_IN_BLOCK,
    rules::glyf::COMPOSITE_CONTOURS,
    rules::glyf::BOUNDING_BOX,
    rules::glyf::END_POINTS_INCREASING,
    rules::glyf::OVERLAP_SIMPLE_FIRST,
    rules::glyf::SIMPLE_FLAGS_RESERVED,
    rules::glyf::COMPOSITE_ACYCLIC,
    rules::glyf::MAX_COMPONENT_DEPTH,
    rules::glyf::COMPOSITES_NOT_NESTED,
    rules::glyf::OVERLAP_COMPOUND_FIRST,
    rules::glyf::COMPOSITE_FLAGS_RESERVED,
    rules::glyf::FIRST_COMPONENT_OFFSET,
    rules::glyf::TRANSFORM_FLAGS_EXCLUSIVE,
    rules::glyf::COMPONENT_OFFSET_FLAGS,
    rules::hinting::GASP_VERSION,
    rules::hinting::GASP_LENGTH,
    rules::hinting::GASP_RANGES_SORTED,
    rules::hinting::GASP_LAST_RANGE_SENTINEL,
    rules::hinting::GASP_BEHAVIOR_RESERVED,
    rules::hinting::GASP_VERSION_1_FLAGS,
    rules::hinting::CVT_LENGTH,
    rules::post::VERSION,
    rules::post::VERSION_DEPRECATED,
    rules::post::VERSION_WITH_CFF,
    rules::post::NUM_GLYPHS_MATCHES_MAXP,
    rules::post::GLYPH_NAME_LENGTH,
    rules::os2::VERSION,
    rules::os2::LENGTH,
    rules::os2::WEIGHT_CLASS,
    rules::os2::WIDTH_CLASS,
    rules::os2::FS_TYPE_RESERVED,
    rules::os2::FS_TYPE_EXCLUSIVE,
    rules::os2::SIZES_POSITIVE,
    rules::os2::UNICODE_RANGE_RESERVED,
    rules::os2::FS_SELECTION_RESERVED,
    rules::os2::FS_SELECTION_REGULAR,
    rules::os2::OPTICAL_SIZE_ORDER,
    rules::os2::OPTICAL_SIZE_LIMITS,
    rules::os2::STRIKEOUT_MATCHES_UNDERLINE,
    rules::os2::FIRST_CHAR_INDEX_SUPPLEMENTARY,
    rules::os2::LAST_CHAR_INDEX_SUPPLEMENTARY,
    rules::os2::SYMBOL_CODE_PAGE_BIT,
    rules::os2::HEIGHTS_WITHOUT_LETTERS,
    rules::os2::VARIABLE_USE_TYPO_METRICS,
    rules::os2::VARIABLE_HHEA_MATCHES_TYPO,
    rules::name::RECORDS_SORTED,
    rules::name::VERSION_0_LANGUAGE_IDS,
    rules::name::LANGUAGE_TAG_RANGE,
    rules::name::STRINGS_IN_TABLE,
    rules::name::UNICODE_UTF16,
    rules::name::WINDOWS_UTF16,
    rules::name::LANGUAGE_TAG_UTF16,
    rules::name::RESERVED_NAME_IDS,
    rules::name::NAME_ID_15_RESERVED,
    rules::name::WINDOWS_ENCODING_RESERVED,
    rules::name::VERSION_NUMBER,
    rules::name::VERSION_STRING,
    rules::name::POSTSCRIPT_NAME,
    rules::name::CID_FINDFONT_NAME,
    rules::name::VARIATIONS_PREFIX_IDENTICAL,
    rules::name::WWS_NAMES_WITH_BIT_8,
    rules::name::SUBFAMILY_MATCHES_FS_SELECTION,
    rules::name::WINDOWS_ENCODING_MATCHES_CMAP,
    rules::cmap::ENCODING_RECORDS_SORTED,
    rules::cmap::SUBTABLE_IN_TABLE,
    rules::cmap::FORMAT_14_ENCODING,
    rules::cmap::UNICODE_BMP_FORMAT,
    rules::cmap::UNICODE_FULL_FORMAT,
    rules::cmap::UNICODE_SEQUENCES_FORMAT,
    rules::cmap::FORMAT_13_ENCODING,
    rules::cmap::UNICODE_16_BIT_FORMATS,
    rules::cmap::UNICODE_32_BIT_FORMATS,
    rules::cmap::WINDOWS_ENCODING_RESERVED,
    rules::cmap::WINDOWS_BMP_FORMAT,
    rules::cmap::WINDOWS_FULL_FORMAT,
    rules::cmap::CUSTOM_ENCODING_RANGE,
    rules::cmap::LANGUAGE_ZERO,
    rules::cmap::RESERVED_ZERO,
    rules::cmap::FORMAT_4_RESERVED_PAD,
    rules::cmap::FORMAT_4_LAST_SEGMENT,
    rules::cmap::FORMAT_4_SEARCH_FIELDS,
    rules::cmap::FORMAT_4_SEGMENTS_SORTED,
    rules::cmap::GROUPS_SORTED,
    rules::cmap::VARIATION_SELECTORS_SORTED,
    rules::cmap::VARIATION_SELECTORS_UNIQUE,
    rules::cmap::DEFAULT_UVS_RANGE_LIMIT,
    rules::cmap::DEFAULT_UVS_RANGES_SORTED,
    rules::cmap::DEFAULT_UVS_RANGES_OVERLAP,
    rules::cmap::NON_DEFAULT_UVS_SORTED,
    rules::cmap::NON_DEFAULT_UVS_UNIQUE,
    rules::cmap::SUPERSET_32_BIT,
    rules::cmap::DEFAULT_UVS_IN_UNICODE,
    rules::cff::NAME_INDEX_ONE_FONT,
    rules::cff::CHARSTRING_TYPE_2,
    rules::cff::NUM_GLYPHS_MATCHES_CHARSTRINGS,
    rules::cff::OFFSIZE_RANGE,
    rules::cff::INDEX_FIRST_OFFSET,
    rules::cff::INDEX_OFFSETS_ASCENDING,
    rules::cff::FONT_NAME_CHARACTERS,
    rules::cff::DICT_RESERVED_BYTES,
    rules::cff::DICT_RESERVED_OPERATORS,
    rules::cff::REAL_NUMBER_RESERVED_NIBBLE,
    rules::cff::CID_NO_ENCODING,
    rules::cff::CID_TOP_DICT_BEGINS_WITH_ROS,
    rules::cff::SYNTHETIC_BASE_FIRST,
    rules::cff::CHARSTRINGS_NOTDEF,
    rules::cff::CHARSET_UNIQUE,
    rules::cff::CID_CHARSET_NOT_PREDEFINED,
    rules::cff::PRIVATE_DICT_REQUIRED,
    rules::cff::BLUES_ORDER,
    rules::cff::FDSELECT_FIRST_RANGE,
    rules::cff::FDSELECT_RANGES_INCREASING,
    rules::cff::FDSELECT_SENTINEL,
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
            outcome: match (rule.check)(&font) {
                Ok(failures) if failures.is_empty() => Outcome::Pass,
                Ok(failures) => Outcome::Fail(failures),
                Err(outcome) => outcome,
            },
        })
        .collect())
}
