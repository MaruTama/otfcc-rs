//! CFF has no components. A glyph of a CFF font's JSON with `references`
//! was written with an empty charstring, while its left side bearing came
//! from the box of what it referred to (#705). The references are now
//! drawn into the glyph as contours, each placed by its matrix and offset,
//! nested ones too.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccbuild, otfccdump, payload, run_ok, scratch_dir};

#[test]
fn references_of_a_cff_glyph_become_contours() {
    let build = scratch_dir("cff-references");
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
    let off = |x: i32, y: i32| serde_json::json!({ "x": x, "y": y, "on": false });
    let glyphs = [
        (
            "rf.box",
            serde_json::json!({ "advanceWidth": 500, "contours": [[
                on(100, 100), on(300, 100), off(300, 200), off(250, 300), on(100, 300)
            ]] }),
        ),
        (
            "rf.moved",
            serde_json::json!({ "advanceWidth": 500, "references": [
                { "glyph": "rf.box", "x": 50, "y": -20 }
            ] }),
        ),
        (
            // Its own contour, then rf.moved scaled: rf.box is placed by
            // rf.moved's offset and then by this glyph's matrix and offset.
            "rf.nested",
            serde_json::json!({ "advanceWidth": 600, "contours": [[
                on(0, 0), on(10, 0), on(10, 10)
            ]], "references": [
                { "glyph": "rf.moved", "x": 5, "y": 7, "a": 2, "b": 0, "c": 0, "d": 0.5 }
            ] }),
        ),
    ];
    for (name, glyph) in &glyphs {
        font["glyph_order"]
            .as_array_mut()
            .unwrap()
            .push((*name).into());
        font["glyf"][*name] = glyph.clone();
    }
    let input = build.join("input.json");
    std::fs::write(&input, serde_json::to_vec(&font).unwrap()).unwrap();
    let otf = build.join("references.otf");
    run_ok(
        "build",
        &otfccbuild(),
        &[input.as_os_str(), OsStr::new("-o"), otf.as_os_str()],
    );
    let dumped = build.join("references.json");
    run_ok(
        "dump",
        &otfccdump(),
        &[otf.as_os_str(), OsStr::new("-o"), dumped.as_os_str()],
    );
    let dump: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&dumped).unwrap()).unwrap();

    let moved = serde_json::json!([[
        on(150, 80),
        on(350, 80),
        off(350, 180),
        off(300, 280),
        on(150, 280)
    ]]);
    assert_eq!(dump["glyf"]["rf.moved"]["contours"], moved);
    assert!(dump["glyf"]["rf.moved"].get("references").is_none());
    // rf.box in rf.nested: x = 5 + 2 * (x + 50), y = 7 + 0.5 * (y - 20).
    let nested = serde_json::json!([
        [on(0, 0), on(10, 0), on(10, 10)],
        [
            on(305, 47),
            on(705, 47),
            off(705, 97),
            off(605, 147),
            on(305, 147)
        ]
    ]);
    assert_eq!(dump["glyf"]["rf.nested"]["contours"], nested);
    assert!(dump["glyf"]["rf.nested"].get("references").is_none());
}
