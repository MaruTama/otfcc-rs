//! A CFF FontMatrix [a b c d tx ty] maps (x, y) to (a·x + c·y + tx,
//! b·x + d·y + ty), as PostScript defines it (PLRM 4.3.3); otfcc read it as
//! (a·x + b·y, c·x + d·y), which slants the wrong way (#668). FreeType
//! draws the test font's A with x moved by y, as here.
//!
//! `cff.matrix-slant.otf` is Cormorant's A with the matrix
//! [0.001 0 0.0002 0.001 0 0].
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccdump, payload, run_ok, scratch_dir};

fn dump(font: std::path::PathBuf, name: &str) -> serde_json::Value {
    let out = scratch_dir("cff-font-matrix").join(format!("{name}.json"));
    run_ok(
        "dump",
        &otfccdump(),
        &[font.as_os_str(), OsStr::new("-o"), out.as_os_str()],
    );
    serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap()
}

fn points(glyph: &serde_json::Value) -> Vec<(f64, f64)> {
    glyph["contours"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| c.as_array().unwrap().iter())
        .map(|p| (p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap()))
        .collect()
}

#[test]
fn a_slanted_matrix_moves_x_by_y() {
    let plain = dump(payload("Cormorant-Medium.otf"), "plain");
    let slant = dump(payload("cffspecial").join("cff.matrix-slant.otf"), "slant");
    let expected: Vec<(f64, f64)> = points(&plain["glyf"]["A"])
        .into_iter()
        .map(|(x, y)| (x + 0.2 * y, y))
        .collect();
    let got = points(&slant["glyf"]["A"]);
    assert_eq!(got.len(), expected.len());
    for (g, e) in got.iter().zip(&expected) {
        assert!(
            (g.0 - e.0).abs() < 1.0 && (g.1 - e.1).abs() < 1e-6,
            "{g:?} for {e:?}"
        );
    }
}
