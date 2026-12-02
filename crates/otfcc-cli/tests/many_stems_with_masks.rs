//! A hint or counter mask holds a flag for up to 256 stems. A glyph with
//! more stems and a mask made otfccbuild panic (index out of bounds) when
//! the masks were renumbered and written; the fuzz job found it through a
//! CFF font. The flags past 256 stems are now off.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccbuild, otfccdump, payload, run_ok, scratch_dir};

#[test]
fn a_mask_over_more_than_256_stems_builds() {
    let build = scratch_dir("many-stems-with-masks");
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
    let on = |x: i32, y: i32| serde_json::json!({ "x": x, "y": y, "on": true });
    let stems: Vec<_> = (0..300)
        .map(|i| serde_json::json!({ "position": i * 3, "width": 1 }))
        .collect();
    let mask = serde_json::json!({
        "contoursBefore": 0, "pointsBefore": 0, "maskH": vec![true; 300], "maskV": [],
    });
    font["glyph_order"]
        .as_array_mut()
        .unwrap()
        .push("many".into());
    font["glyf"]["many"] = serde_json::json!({
        "advanceWidth": 500,
        "contours": [[on(0, 0), on(500, 0), on(500, 700)]],
        "stemH": stems,
        "hintMasks": [mask.clone()],
        "contourMasks": [mask],
    });
    let input = build.join("input.json");
    std::fs::write(&input, serde_json::to_vec(&font).unwrap()).unwrap();
    let otf = build.join("many.otf");
    run_ok(
        "build",
        &otfccbuild(),
        &[input.as_os_str(), OsStr::new("-o"), otf.as_os_str()],
    );
    let dumped = build.join("many.json");
    run_ok(
        "dump",
        &otfccdump(),
        &[otf.as_os_str(), OsStr::new("-o"), dumped.as_os_str()],
    );
    let dump: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&dumped).unwrap()).unwrap();
    // The glyph and its masks come back. (How many of the 300 stems do
    // depends on how stems past 24 are split into operators, which is
    // checked apart.)
    let glyph = &dump["glyf"]["many"];
    assert!(!glyph["stemH"].as_array().unwrap().is_empty());
    assert_eq!(glyph["hintMasks"].as_array().map(Vec::len), Some(1));
    assert_eq!(glyph["contourMasks"].as_array().map(Vec::len), Some(1));
}
