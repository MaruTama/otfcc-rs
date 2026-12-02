//! An advance width is an integer in `hmtx`, and a CFF charstring's width
//! must agree with it. A fractional one in the JSON was truncated (523.5 to
//! 523, -0.5 towards zero); it is now rounded half up, as fontTools' otRound
//! rounds, in both places and for both outline formats (#668 item 18).
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccbuild, otfccdump, payload, run_ok, scratch_dir};

fn round_trip(font: &str, stem: &str, widths: &[(&str, f64)]) -> serde_json::Value {
    let build = scratch_dir(&format!("fractional-advance-{stem}"));
    let base = build.join("base.json");
    run_ok(
        "base dump",
        &otfccdump(),
        &[
            payload(font).as_os_str(),
            OsStr::new("-o"),
            base.as_os_str(),
        ],
    );
    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&base).unwrap()).unwrap();
    for (glyph, width) in widths {
        json["glyf"][*glyph]["advanceWidth"] = (*width).into();
    }
    let input = build.join("input.json");
    std::fs::write(&input, serde_json::to_vec(&json).unwrap()).unwrap();
    let out = build.join("out.font");
    run_ok(
        "build",
        &otfccbuild(),
        &[input.as_os_str(), OsStr::new("-o"), out.as_os_str()],
    );
    let dumped = build.join("out.json");
    run_ok(
        "dump",
        &otfccdump(),
        &[out.as_os_str(), OsStr::new("-o"), dumped.as_os_str()],
    );
    serde_json::from_str(&std::fs::read_to_string(&dumped).unwrap()).unwrap()
}

#[test]
fn fractional_advance_widths_are_rounded_half_up() {
    // A CFF font, whose widths are read back from hmtx, and a TrueType one.
    for (font, stem) in [("Cormorant-Medium.otf", "cff"), ("iosevka-r.ttf", "ttf")] {
        let dump = round_trip(font, stem, &[("A", 523.5), ("B", 600.25), ("C", 599.75)]);
        for (glyph, expected) in [("A", 524), ("B", 600), ("C", 600)] {
            assert_eq!(
                dump["glyf"][glyph]["advanceWidth"], expected,
                "{font}: glyph {glyph}"
            );
        }
    }
}
