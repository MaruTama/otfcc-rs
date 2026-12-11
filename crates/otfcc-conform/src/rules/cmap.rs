//! Rules of the `cmap` chapter.
use crate::{Document, Outcome, Requirement, Rule, Source};
use otfcc_binary::{FontReader, ReadError};

/// The `language` field of the subtable at `offset`. Format 14 has no such
/// field and counts as language 0. `None` is a format the specification does
/// not define.
fn language(cmap: &FontReader<'_>, offset: u32) -> Result<Option<u32>, ReadError> {
    let mut subtable = cmap.at(offset as usize)?;
    Ok(match subtable.u16()? {
        0 | 2 | 4 | 6 => {
            subtable.skip(2)?;
            Some(u32::from(subtable.u16()?))
        }
        8 | 10 | 12 | 13 => {
            subtable.skip(6)?;
            Some(subtable.u32()?)
        }
        14 => Some(0),
        _ => None,
    })
}

type Key = (u16, u16, u32);

fn keys(table: &[u8]) -> Result<Result<Vec<Key>, String>, ReadError> {
    let cmap = FontReader::new(table);
    let mut header = cmap.at(2)?;
    let count = header.u16()?;
    let mut keys = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let platform = header.u16()?;
        let encoding = header.u16()?;
        let offset = header.u32()?;
        match language(&cmap, offset)? {
            Some(language) => keys.push((platform, encoding, language)),
            None => {
                return Ok(Err(format!(
                    "the subtable at offset {offset} has a format the specification does not define"
                )));
            }
        }
    }
    Ok(Ok(keys))
}

fn describe((platform, encoding, language): Key) -> String {
    format!("platform {platform}, encoding {encoding}, language {language}")
}

pub(crate) const ENCODING_RECORDS_SORTED: Rule = Rule {
    id: "cmap/encoding-records-sorted",
    source: Source {
        document: Document::OpenType,
        section: "cmap, Encoding records and encodings",
    },
    requirement: Requirement::Must,
    summary: "The encoding records must be sorted by platform ID, then encoding ID, then the subtable's language, and each combination may appear only once.",
    check: |font| {
        let Some(record) = font.record(b"cmap") else {
            return Outcome::NotApplicable("the font has no 'cmap' table");
        };
        let Some(table) = font.table(record) else {
            return Outcome::Undecided("the file does not hold all of 'cmap'".to_owned());
        };
        let keys = match keys(table) {
            Ok(Ok(keys)) => keys,
            Ok(Err(why)) => return Outcome::Undecided(why),
            Err(_) => {
                return Outcome::Undecided(
                    "'cmap' ends inside its encoding records or a subtable header".to_owned(),
                );
            }
        };
        let failures: Vec<String> = keys
            .windows(2)
            .filter(|pair| pair[0] >= pair[1])
            .map(|pair| {
                if pair[0] == pair[1] {
                    format!("{} appears more than once", describe(pair[0]))
                } else {
                    format!("{} comes before {}", describe(pair[0]), describe(pair[1]))
                }
            })
            .collect();
        if failures.is_empty() {
            Outcome::Pass
        } else {
            Outcome::Fail(failures)
        }
    },
};
