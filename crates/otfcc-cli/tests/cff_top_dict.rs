//! Top DICT operators that otfcc did not read were lost in a dump and a
//! build (#668 items 10 and 11): KRName's CIDFontVersion of 1 and a test
//! font's UniqueID were gone, and so were XUID, PostScript, PaintType,
//! BaseFontName, BaseFontBlend, CIDFontRevision, CIDFontType and UIDBase.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccbuild, otfccdump, payload, run_ok, scratch_dir};

fn dump(font: &std::path::Path, out: &std::path::Path) -> serde_json::Value {
    run_ok(
        "dump",
        &otfccdump(),
        &[font.as_os_str(), OsStr::new("-o"), out.as_os_str()],
    );
    serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap()
}

#[test]
fn top_dict_operators_of_the_font_are_dumped() {
    let build = scratch_dir("cff-top-dict-dump");
    let kr = dump(&payload("KRName-Regular.otf"), &build.join("kr.json"));
    assert_eq!(kr["CFF_"]["cidFontVersion"], 1.0);
    let abs = dump(
        &payload("cffspecial").join("cff.abs.otf"),
        &build.join("abs.json"),
    );
    assert_eq!(abs["CFF_"]["uniqueID"], 1.0);
}

#[test]
fn top_dict_operators_survive_a_build() {
    let build = scratch_dir("cff-top-dict-build");
    let mut font = dump(&payload("KRName-Regular.otf"), &build.join("base.json"));
    let fields = serde_json::json!({
        "cidFontVersion": 1.5,
        "cidFontRevision": 2.0,
        "cidFontType": 0,
        "UIDBase": 4000000,
        "uniqueID": 4123456,
        "xuid": [6, 1, 2, 3],
        "paintType": 2,
        "postScript": "/FSType 8 def /OrigFontType /TrueType def",
        "baseFontName": "Base-Regular",
        "baseFontBlend": [0, 0.5, -0.25],
    });
    for (key, value) in fields.as_object().unwrap() {
        font["CFF_"][key] = value.clone();
    }
    let input = build.join("input.json");
    std::fs::write(&input, serde_json::to_vec(&font).unwrap()).unwrap();
    let otf = build.join("fields.otf");
    run_ok(
        "build",
        &otfccbuild(),
        &[input.as_os_str(), OsStr::new("-o"), otf.as_os_str()],
    );
    let again = dump(&otf, &build.join("again.json"));
    for (key, value) in fields.as_object().unwrap() {
        if key == "cidFontType" {
            // 0 is the default, which the dump leaves out.
            assert!(again["CFF_"].get(key.as_str()).is_none(), "{key}");
            continue;
        }
        let got = &again["CFF_"][key.as_str()];
        let same = match (got.as_f64(), value.as_f64()) {
            (Some(a), Some(b)) => a == b,
            _ => match (got.as_array(), value.as_array()) {
                (Some(a), Some(b)) => {
                    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.as_f64() == y.as_f64())
                }
                _ => got == value,
            },
        };
        assert!(same, "{key}: {got} after the build, {value} before");
    }
}
