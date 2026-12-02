//! `hmtx` and `vmtx` store an advance as an unsigned 16-bit number. One the
//! JSON gives outside 0..=65535 was written as the nearest number that fits
//! without a word, so a typo in an edited dump went unnoticed (#755). The
//! number written is the same; otfccbuild now says so.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccbuild, otfccdump, payload, repo_root, run_ok, scratch_dir};

/// Builds iosevka with the given advance widths and returns what was
/// written on stderr and the dump of the built font.
fn build_with(stem: &str, widths: &[(&str, i64)]) -> (String, serde_json::Value) {
    build_edited(stem, |json| {
        for (glyph, width) in widths {
            json["glyf"][*glyph]["advanceWidth"] = (*width).into();
        }
    })
}

fn build_edited(stem: &str, edit: impl Fn(&mut serde_json::Value)) -> (String, serde_json::Value) {
    let build = scratch_dir(&format!("advance-out-of-range-{stem}"));
    let base = build.join("base.json");
    run_ok(
        "base dump",
        &otfccdump(),
        &[
            payload("iosevka-r.ttf").as_os_str(),
            OsStr::new("-o"),
            base.as_os_str(),
        ],
    );
    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&base).unwrap()).unwrap();
    edit(&mut json);
    let input = build.join("input.json");
    std::fs::write(&input, serde_json::to_vec(&json).unwrap()).unwrap();
    let out = build.join("out.ttf");
    let built = std::process::Command::new(otfccbuild())
        .args([input.as_os_str(), OsStr::new("-o"), out.as_os_str()])
        .current_dir(repo_root())
        .output()
        .unwrap();
    assert!(built.status.success(), "build: {}", built.status);
    let dumped = build.join("out.json");
    run_ok(
        "dump",
        &otfccdump(),
        &[out.as_os_str(), OsStr::new("-o"), dumped.as_os_str()],
    );
    (
        String::from_utf8(built.stderr).unwrap(),
        serde_json::from_str(&std::fs::read_to_string(&dumped).unwrap()).unwrap(),
    )
}

#[test]
fn an_advance_that_does_not_fit_is_reported() {
    let (stderr, dump) = build_with("bad", &[("A", 70000), ("B", -5), ("C", 65535)]);
    for (glyph, written) in [("A", 65535), ("B", 0), ("C", 65535)] {
        assert_eq!(
            dump["glyf"][glyph]["advanceWidth"], written,
            "glyph {glyph}"
        );
    }
    for (glyph, given, written) in [("A", "70000", "65535"), ("B", "-5", "0")] {
        assert!(
            stderr.lines().any(|line| line.contains("[WARNING]")
                && line.contains(&format!("glyph {glyph} "))
                && line.contains(given)
                && line.contains(written)),
            "no warning for glyph {glyph} in:\n{stderr}"
        );
    }
    // 65535 fits: glyph C is not mentioned.
    assert!(!stderr.contains("glyph C "), "{stderr}");
}

#[test]
fn advances_that_fit_are_built_without_a_warning() {
    let (stderr, _) = build_with("good", &[("A", 0), ("B", 65535)]);
    assert!(!stderr.contains("does not fit"), "{stderr}");
}

/// iosevka has no `vhea`, so no advance height is written and there is
/// nothing to report about one.
#[test]
fn an_advance_height_that_is_not_written_is_not_reported() {
    let (stderr, _) = build_edited("height", |json| {
        json["glyf"]["A"]["advanceHeight"] = 70000.into();
    });
    assert!(!stderr.contains("does not fit"), "{stderr}");
}
