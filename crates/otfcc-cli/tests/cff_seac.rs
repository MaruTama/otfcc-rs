//! An endchar with four arguments (seac) draws a base glyph and an accent
//! moved by (adx, ady), both named by their Standard Encoding codes (5177
//! appendix C). otfcc drew nothing and took the accent's code for the
//! width (#668 item 1). `cff.seac.otf` is Cormorant's A, acute and Aacute,
//! with Aacute as `188 180 140 65 194 endchar` (width 706 = 188 + the
//! nominal width 518, A is code 65 and acute 194).
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccdump, payload, run_ok, scratch_dir};

#[test]
fn seac_draws_the_base_and_the_moved_accent() {
    let build = scratch_dir("cff-seac");
    let json = build.join("seac.json");
    run_ok(
        "dump",
        &otfccdump(),
        &[
            payload("cffspecial").join("cff.seac.otf").as_os_str(),
            OsStr::new("-o"),
            json.as_os_str(),
        ],
    );
    let dump: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    let glyf = &dump["glyf"];
    assert_eq!(glyf["Aacute"]["advanceWidth"], 706);
    let moved = |contours: &serde_json::Value, dx: i64, dy: i64| -> Vec<(i64, i64)> {
        contours
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|c| c.as_array().unwrap().iter())
            .map(|p| (p["x"].as_i64().unwrap() + dx, p["y"].as_i64().unwrap() + dy))
            .collect()
    };
    let mut expected = moved(&glyf["A"]["contours"], 0, 0);
    expected.extend(moved(&glyf["acute"]["contours"], 180, 140));
    assert_eq!(moved(&glyf["Aacute"]["contours"], 0, 0), expected);
}
