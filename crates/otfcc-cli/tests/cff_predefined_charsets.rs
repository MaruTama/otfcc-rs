//! A Top DICT's charset offset of 0, 1 or 2 selects the ISOAdobe, Expert
//! or ExpertSubset charset (5176 §13, appendix C). otfcc named no glyph
//! from them, so the names came from cmap instead (#668 item 15). The test
//! fonts, made with fontTools with no names in `post`, have glyphs in the
//! order of the first six names of ISOAdobe and of Expert.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccdump, payload, run_ok, scratch_dir};

fn glyph_order(font: &str) -> Vec<String> {
    let out = scratch_dir("cff-predefined-charsets").join(format!("{font}.json"));
    run_ok(
        "dump",
        &otfccdump(),
        &[
            payload("cffspecial").join(font).as_os_str(),
            OsStr::new("-o"),
            out.as_os_str(),
        ],
    );
    let dump: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    dump["glyph_order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn predefined_charsets_name_the_glyphs() {
    assert_eq!(
        glyph_order("cff.charset-isoadobe.otf"),
        [
            ".notdef",
            "space",
            "exclam",
            "quotedbl",
            "numbersign",
            "dollar"
        ]
    );
    assert_eq!(
        glyph_order("cff.charset-expert.otf"),
        [
            ".notdef",
            "space",
            "exclamsmall",
            "Hungarumlautsmall",
            "dollaroldstyle",
            "dollarsuperior"
        ]
    );
}
