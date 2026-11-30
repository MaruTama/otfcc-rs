//! A CFF contour of one point (a lone moveto) was written by otfccbuild
//! but lost by otfccdump, which took its only point for a closing point
//! repeating the first. Built again, the glyph's box and left side bearing
//! changed (#705). fontTools reads the moveto as a contour, as otfccdump
//! does now.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccbuild, otfccdump, payload, run_ok, scratch_dir};

#[test]
fn a_one_point_contour_survives_a_round_trip() {
    let build = scratch_dir("cff-single-point");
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
    let one = serde_json::json!([[on(100, 700)]]);
    let mixed = serde_json::json!([[on(100, 100), on(300, 100), on(300, 300)], [on(-50, 900)]]);
    for (name, contours) in [("pt.one", &one), ("pt.mixed", &mixed)] {
        font["glyph_order"]
            .as_array_mut()
            .unwrap()
            .push(name.into());
        font["glyf"][name] = serde_json::json!({ "advanceWidth": 500, "contours": contours });
    }
    let input = build.join("input.json");
    std::fs::write(&input, serde_json::to_vec(&font).unwrap()).unwrap();

    // Built, dumped, built and dumped again: the one-point contours are
    // read back both times, and the font's box, which they widen, stays.
    let round_trip = |from: &std::path::Path, stem: &str| {
        let otf = build.join(format!("{stem}.otf"));
        let json = build.join(format!("{stem}.json"));
        run_ok(
            "build",
            &otfccbuild(),
            &[from.as_os_str(), OsStr::new("-o"), otf.as_os_str()],
        );
        run_ok(
            "dump",
            &otfccdump(),
            &[otf.as_os_str(), OsStr::new("-o"), json.as_os_str()],
        );
        let dump: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
        (dump, json)
    };
    let (first, first_json) = round_trip(&input, "first");
    let (second, _) = round_trip(&first_json, "second");
    for dump in [&first, &second] {
        assert_eq!(dump["glyf"]["pt.one"]["contours"], one);
        assert_eq!(dump["glyf"]["pt.mixed"]["contours"], mixed);
    }
    let bbox = |dump: &serde_json::Value| {
        ["xMin", "yMin", "xMax", "yMax"].map(|k| dump["head"][k].clone())
    };
    assert_eq!(bbox(&first), bbox(&second));
}
