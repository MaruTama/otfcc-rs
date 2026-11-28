//! A glyph without variation data has two equal offsets in `gvar`. Only the
//! first was read, so the data of the next glyph that has some was applied
//! to it: in `gvar-test.ttf` the empty `.notdef` and `space` got an advance
//! that varies by 70 and an origin that varies by -20, from the points of
//! `A` (#728).

mod support;

use std::ffi::OsStr;
use support::{otfccdump, payload, run_ok, scratch_dir};

#[test]
fn a_glyph_without_variation_data_does_not_vary() {
    let build = scratch_dir("variable-empty-glyph");
    let dumped = build.join("gvar-test.json");
    run_ok(
        "dump",
        &otfccdump(),
        &[
            payload("gvar-test.ttf").as_os_str(),
            OsStr::new("-o"),
            dumped.as_os_str(),
        ],
    );
    let dump: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&dumped).expect("the dump is written"))
            .expect("the dump is JSON");
    for name in [".notdef", "space"] {
        let glyph = &dump["glyf"][name];
        assert_eq!(glyph["advanceWidth"], 600, "{name}");
        assert!(glyph.get("horizontalOrigin").is_none(), "{name}: {glyph}");
    }
    // `A` has variation data: its points and its origin still vary.
    let a = &dump["glyf"]["A"];
    assert!(a["contours"][0][0]["x"].is_array());
    assert!(a["horizontalOrigin"].is_array());
}
