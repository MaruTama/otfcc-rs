//! A CFF FontMatrix [a b c d tx ty] maps (x, y) to (a·x + c·y + tx,
//! b·x + d·y + ty), as PostScript defines it (PLRM 4.3.3); otfcc read it as
//! (a·x + b·y, c·x + d·y), which slants the wrong way. In a CID font, a
//! glyph's points go through its FD's matrix and then the Top DICT's; otfcc
//! used the FD's alone (#668 item 7).
//!
//! `cff.matrix-slant.otf` is Cormorant's A with the matrix
//! [0.001 0 0.0002 0.001 0 0]; `cid.matrix-top.otf` is KRName's first glyphs
//! with an identity FD matrix and [0.002 0 0 0.002 0 0] in the Top DICT.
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

#[test]
fn a_cid_fonts_top_matrix_applies_after_the_fd_matrix() {
    let plain = dump(payload("KRName-Regular.otf"), "kr");
    let top = dump(payload("cffspecial").join("cid.matrix-top.otf"), "top");
    for name in [".notdef", "CID2"] {
        let expected: Vec<(f64, f64)> = points(&plain["glyf"][name])
            .into_iter()
            .map(|(x, y)| (2.0 * x, 2.0 * y))
            .collect();
        assert_eq!(points(&top["glyf"][name]), expected, "{name}");
    }
}
