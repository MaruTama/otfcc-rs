//! Rules of the `OS/2` chapter.
use crate::sfnt::{Sfnt, u16_at, u32_at};
use crate::{Document, Outcome, Requirement, Rule, Source};

const fn os2(section: &'static str) -> Source {
    Source {
        document: Document::OpenType,
        chapter: "os2",
        section,
    }
}

const FORMATS: Source = os2("OS/2 Table Formats");
const FS_TYPE: Source = os2("fsType");
const FS_SELECTION: Source = os2("fsSelection");
const VARIATIONS: Source = os2("OS/2 Table and OpenType Font Variations");

/// The length of each version of the table. Apple's version 0 stops after
/// `usLastCharIndex`, and the chapter tells readers to expect such tables.
const LENGTHS: [usize; 6] = [68, 86, 96, 96, 96, 100];
const FS_TYPE_AT: usize = 8;
const FS_SELECTION_AT: usize = 62;
const TYPO_ASCENDER: usize = 68;
/// The length of a table that has the typographic line metrics.
const WITH_TYPO: usize = 74;
const USE_TYPO_METRICS: u16 = 1 << 7;

/// The table and its version. Every version has the fields up to
/// `usLastCharIndex`.
fn table<'a>(font: &Sfnt<'a>) -> Result<(&'a [u8], u16), Outcome> {
    let table = font.need(b"OS/2", LENGTHS[0])?;
    Ok((table, u16_at(table, 0)))
}

/// The table, when it is of `version` or later and as long as `len`.
fn from_version<'a>(font: &Sfnt<'a>, version: u16, len: usize) -> Result<&'a [u8], Outcome> {
    let (_, found) = table(font)?;
    if found < version {
        return Err(Outcome::NotApplicable(format!(
            "the 'OS/2' table is version {found}"
        )));
    }
    font.need(b"OS/2", len)
}

fn when(broken: bool, message: String) -> Vec<String> {
    if broken { vec![message] } else { Vec::new() }
}

pub(crate) const VERSION: Rule = Rule {
    id: "os2/version",
    source: FORMATS,
    requirement: Requirement::Defined,
    summary: "The version is one of 0 to 5.",
    quote: "Six versions of the OS/2 table have been defined: versions 0 to 5.",
    check: |font| {
        let (_, version) = table(font)?;
        Ok(when(version > 5, format!("the version is {version}")))
    },
};

pub(crate) const LENGTH: Rule = Rule {
    id: "os2/length",
    source: FORMATS,
    requirement: Requirement::Defined,
    summary: "The table is as long as the fields of its version.",
    quote: "The format of version 5 is as follows:",
    check: |font| {
        let (table, version) = table(font)?;
        let Some(&needed) = LENGTHS.get(usize::from(version)) else {
            return Err(Outcome::Undecided(format!("the version is {version}")));
        };
        Ok(when(
            table.len() < needed,
            format!(
                "the table is {} bytes; version {version} has {needed}",
                table.len()
            ),
        ))
    },
};

pub(crate) const WEIGHT_CLASS: Rule = Rule {
    id: "os2/weight-class",
    source: os2("usWeightClass"),
    requirement: Requirement::Defined,
    summary: "usWeightClass is a value from 1 to 1000.",
    quote: "Values from 1 to 1000 are valid.",
    check: |font| {
        let weight = u16_at(table(font)?.0, 4);
        Ok(when(
            !(1..=1000).contains(&weight),
            format!("usWeightClass is {weight}"),
        ))
    },
};

pub(crate) const WIDTH_CLASS: Rule = Rule {
    id: "os2/width-class",
    source: os2("usWidthClass"),
    requirement: Requirement::Defined,
    summary: "usWidthClass is a value from 1 to 9.",
    quote: "The valid usWidthClass values are shown in the following table.",
    check: |font| {
        let width = u16_at(table(font)?.0, 6);
        Ok(when(
            !(1..=9).contains(&width),
            format!("usWidthClass is {width}"),
        ))
    },
};

pub(crate) const FS_TYPE_RESERVED: Rule = Rule {
    id: "os2/fs-type-reserved",
    source: FS_TYPE,
    requirement: Requirement::Must,
    summary: "Bit 0, bits 4 to 7 and bits 10 to 15 of fsType are reserved and must be zero.",
    quote: "bit 0 is permanently reserved and must be zero",
    check: |font| {
        let fs_type = u16_at(table(font)?.0, FS_TYPE_AT);
        Ok(when(
            fs_type & 0xFCF1 != 0,
            format!("fsType is 0x{fs_type:04X}"),
        ))
    },
};

pub(crate) const FS_TYPE_EXCLUSIVE: Rule = Rule {
    id: "os2/fs-type-exclusive",
    source: FS_TYPE,
    requirement: Requirement::Must,
    summary: "From version 3, a font must set at most one of bits 1, 2 and 3 of fsType.",
    quote: "Valid fonts must set at most one of bits 1, 2 or 3",
    check: |font| {
        let fs_type = u16_at(from_version(font, 3, LENGTHS[0])?, FS_TYPE_AT);
        Ok(when(
            (fs_type & 0x000E).count_ones() > 1,
            format!("fsType is 0x{fs_type:04X}"),
        ))
    },
};

pub(crate) const SIZES_POSITIVE: Rule = Rule {
    id: "os2/sizes-positive",
    source: os2("ySubscriptXSize"),
    requirement: Requirement::Should,
    summary: "The subscript and superscript sizes and the strikeout size should be greater than 0.",
    quote: "Should be > 0.",
    check: |font| {
        let (table, _) = table(font)?;
        let fields = [
            ("ySubscriptXSize", 10),
            ("ySubscriptYSize", 12),
            ("ySuperscriptXSize", 18),
            ("ySuperscriptYSize", 20),
            ("yStrikeoutSize", 26),
        ];
        Ok(fields
            .iter()
            .map(|&(name, at)| (name, u16_at(table, at).cast_signed()))
            .filter(|&(_, size)| size <= 0)
            .map(|(name, size)| format!("{name} is {size}"))
            .collect())
    },
};

pub(crate) const UNICODE_RANGE_RESERVED: Rule = Rule {
    id: "os2/unicode-range-reserved",
    source: os2("ulUnicodeRange1, ulUnicodeRange2, ulUnicodeRange3, ulUnicodeRange4"),
    requirement: Requirement::Must,
    summary: "Bits 123 to 127 of the Unicode ranges are reserved and must be zero.",
    quote: "123-127 | Reserved",
    check: |font| {
        // Bits 96 to 127 are ulUnicodeRange4.
        let range4 = u32_at(from_version(font, 1, LENGTHS[1])?, 54);
        Ok(when(
            range4 >> 27 != 0,
            format!("ulUnicodeRange4 is 0x{range4:08X}"),
        ))
    },
};

pub(crate) const FS_SELECTION_RESERVED: Rule = Rule {
    id: "os2/fs-selection-reserved",
    source: FS_SELECTION,
    requirement: Requirement::Must,
    summary: "Bits 7 to 15 of fsSelection must be 0 in versions 0 to 3, and bits 10 to 15 in versions 4 and 5.",
    quote: "Bits 10 to 15 are reserved and must be set to 0.",
    check: |font| {
        let (table, version) = table(font)?;
        let selection = u16_at(table, FS_SELECTION_AT);
        let reserved: u16 = if version < 4 { 0xFF80 } else { 0xFC00 };
        Ok(when(
            selection & reserved != 0,
            format!("fsSelection is 0x{selection:04X} in a version {version} table"),
        ))
    },
};

pub(crate) const FS_SELECTION_REGULAR: Rule = Rule {
    id: "os2/fs-selection-regular",
    source: FS_SELECTION,
    requirement: Requirement::Must,
    summary: "If bit 6 of fsSelection (regular) is set, bits 0 (italic) and 5 (bold) must be clear.",
    quote: "If bit 6 is set, then bits 0 and 5 must be clear",
    check: |font| {
        let selection = u16_at(table(font)?.0, FS_SELECTION_AT);
        Ok(when(
            selection & 1 << 6 != 0 && selection & 0x21 != 0,
            format!("fsSelection is 0x{selection:04X}"),
        ))
    },
};

pub(crate) const OPTICAL_SIZE_ORDER: Rule = Rule {
    id: "os2/optical-size-order",
    source: os2("usLowerOpticalPointSize"),
    requirement: Requirement::Must,
    summary: "usLowerOpticalPointSize must be less than usUpperOpticalPointSize.",
    quote: "The usLowerOpticalPointSize value must be less than usUpperOpticalPointSize.",
    check: |font| {
        let table = from_version(font, 5, LENGTHS[5])?;
        let (lower, upper) = (u16_at(table, 96), u16_at(table, 98));
        Ok(when(
            lower >= upper,
            format!("the lower size is {lower} and the upper {upper}"),
        ))
    },
};

pub(crate) const OPTICAL_SIZE_LIMITS: Rule = Rule {
    id: "os2/optical-size-limits",
    source: os2("usLowerOpticalPointSize"),
    requirement: Requirement::Defined,
    summary: "usLowerOpticalPointSize is at most 0xFFFE and usUpperOpticalPointSize at least 2.",
    quote: "The maximum valid value is 0xFFFE.",
    check: |font| {
        let table = from_version(font, 5, LENGTHS[5])?;
        let (lower, upper) = (u16_at(table, 96), u16_at(table, 98));
        let mut failures = when(
            lower == 0xFFFF,
            "usLowerOpticalPointSize is 0xFFFF".to_owned(),
        );
        failures.extend(when(
            upper < 2,
            format!("usUpperOpticalPointSize is {upper}"),
        ));
        Ok(failures)
    },
};

/// The table of a variable font, as long as `len`.
fn in_variable_font<'a>(font: &Sfnt<'a>, len: usize) -> Result<&'a [u8], Outcome> {
    if !font.has(b"fvar") {
        return Err(Outcome::NotApplicable(
            "the font has no 'fvar' table".to_owned(),
        ));
    }
    font.need(b"OS/2", len)
}

pub(crate) const VARIABLE_USE_TYPO_METRICS: Rule = Rule {
    id: "os2/variable-use-typo-metrics",
    source: VARIATIONS,
    requirement: Requirement::Should,
    summary: "In a variable font, the USE_TYPO_METRICS flag of fsSelection should be set.",
    quote: "the USE_TYPO_METRICS flag in the fsSelection field should be set",
    check: |font| {
        let selection = u16_at(in_variable_font(font, LENGTHS[0])?, FS_SELECTION_AT);
        Ok(when(
            selection & USE_TYPO_METRICS == 0,
            format!("fsSelection is 0x{selection:04X}"),
        ))
    },
};

pub(crate) const VARIABLE_HHEA_MATCHES_TYPO: Rule = Rule {
    id: "os2/variable-hhea-matches-typo",
    source: VARIATIONS,
    requirement: Requirement::Should,
    summary: "In a variable font, ascender, descender and lineGap of hhea should equal sTypoAscender, sTypoDescender and sTypoLineGap.",
    quote: "The ascender, descender and lineGap fields in the 'hhea' table should be set to the same values as sTypoAscender, sTypoDescender and sTypoLineGap.",
    check: |font| {
        let os2 = in_variable_font(font, WITH_TYPO)?;
        let hhea = font.need(b"hhea", 10)?;
        let fields = ["ascender", "descender", "lineGap"];
        Ok(fields
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let in_hhea = u16_at(hhea, 4 + 2 * i).cast_signed();
                let in_os2 = u16_at(os2, TYPO_ASCENDER + 2 * i).cast_signed();
                (name, in_hhea, in_os2)
            })
            .filter(|(_, in_hhea, in_os2)| in_hhea != in_os2)
            .map(|(name, in_hhea, in_os2)| {
                format!("{name} is {in_hhea} in 'hhea' and {in_os2} in 'OS/2'")
            })
            .collect())
    },
};
