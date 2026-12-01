//! Several cntrmask operators at one place each give a group of counters,
//! the later ones of lower priority (5177 §4.3). The reader kept only the
//! last, as it rightly does for hintmask (#668 item 5).
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccbuild, otfccdump, payload, run_ok, scratch_dir};

#[test]
fn every_counter_mask_at_one_place_is_kept() {
    let build = scratch_dir("cff-counter-masks");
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
    let stem = |position: i32| serde_json::json!({ "position": position, "width": 20 });
    let mask = |h: [bool; 3]| {
        serde_json::json!({
            "contoursBefore": 0, "pointsBefore": 0, "maskH": h, "maskV": [],
        })
    };
    let masks = serde_json::json!([mask([true, false, true]), mask([false, true, false])]);
    font["glyph_order"]
        .as_array_mut()
        .unwrap()
        .push("cm.glyph".into());
    font["glyf"]["cm.glyph"] = serde_json::json!({
        "advanceWidth": 500,
        "contours": [[on(0, 0), on(400, 0), on(400, 700), on(0, 700)]],
        "stemH": [stem(0), stem(300), stem(680)],
        "contourMasks": masks,
    });
    let input = build.join("input.json");
    std::fs::write(&input, serde_json::to_vec(&font).unwrap()).unwrap();
    let otf = build.join("masks.otf");
    run_ok(
        "build",
        &otfccbuild(),
        &[input.as_os_str(), OsStr::new("-o"), otf.as_os_str()],
    );
    let dumped = build.join("masks.json");
    run_ok(
        "dump",
        &otfccdump(),
        &[otf.as_os_str(), OsStr::new("-o"), dumped.as_os_str()],
    );
    let dump: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&dumped).unwrap()).unwrap();
    let got = &dump["glyf"]["cm.glyph"]["contourMasks"];
    assert_eq!(got.as_array().map(Vec::len), Some(2), "{got}");
    assert_eq!(got[0]["maskH"], serde_json::json!([true, false, true]));
    assert_eq!(got[1]["maskH"], serde_json::json!([false, true, false]));
}
