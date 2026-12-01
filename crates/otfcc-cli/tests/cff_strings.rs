//! CFF strings are 8-bit, and fonts write Latin-1 in them (fontTools does,
//! for © in a notice). otfccdump copied the bytes into the JSON, which was
//! then not UTF-8, and otfccbuild wrote the JSON's UTF-8 bytes back (#733).
//! The strings are now read and written as Latin-1, as fontTools does.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccbuild, otfccdump, payload, run_ok, scratch_dir};

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn cff_strings_are_latin1_in_the_font_and_utf8_in_the_json() {
    let build = scratch_dir("cff-strings");
    let base = build.join("base.json");
    run_ok(
        "base dump",
        &otfccdump(),
        &[
            payload("Cormorant-Medium.otf").as_os_str(),
            OsStr::new("-o"),
            base.as_os_str(),
        ],
    );
    let mut font: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&base).unwrap()).unwrap();
    font["CFF_"]["notice"] = "Copyright \u{a9} 2020 \u{e9}t\u{e9}".into();
    // Not in Latin-1: written as '?'.
    font["CFF_"]["weight"] = "Medium \u{4e00}".into();
    let input = build.join("input.json");
    std::fs::write(&input, serde_json::to_vec(&font).unwrap()).unwrap();
    let otf = build.join("strings.otf");
    run_ok(
        "build",
        &otfccbuild(),
        &[input.as_os_str(), OsStr::new("-o"), otf.as_os_str()],
    );
    let bytes = std::fs::read(&otf).unwrap();
    assert!(contains(&bytes, b"Copyright \xA9 2020 \xE9t\xE9"));
    assert!(contains(&bytes, b"Medium ?"));

    let dumped = build.join("strings.json");
    run_ok(
        "dump",
        &otfccdump(),
        &[otf.as_os_str(), OsStr::new("-o"), dumped.as_os_str()],
    );
    // `read_to_string` fails on JSON that is not UTF-8.
    let dump: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&dumped).unwrap()).unwrap();
    assert_eq!(
        dump["CFF_"]["notice"],
        "Copyright \u{a9} 2020 \u{e9}t\u{e9}"
    );
    assert_eq!(dump["CFF_"]["weight"], "Medium ?");
}
