//! `BASE` gives a script more than its baselines: the extent of its glyphs
//! (MinMax), for the script as a whole, for a language, and for a feature
//! within either. otfcc read the baselines only, so the extents, the
//! languages, and an axis that has extents but no baselines were lost in a
//! dump (#662 items 12 and 13, #660).
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsStr;
use support::{otfccbuild, otfccdump, payload, run_ok, scratch_dir};

/// Builds KRName with `base` as its `BASE` and returns the `BASE` of the
/// built font's dump.
fn build_and_dump(stem: &str, base: &serde_json::Value) -> serde_json::Value {
    let dir = scratch_dir(&format!("base-min-max-{stem}"));
    let source = dir.join("source.json");
    run_ok(
        "source dump",
        &otfccdump(),
        &[
            payload("KRName-Regular.otf").as_os_str(),
            OsStr::new("-o"),
            source.as_os_str(),
        ],
    );
    let mut font: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&source).unwrap()).unwrap();
    font["BASE"] = base.clone();
    let input = dir.join("input.json");
    std::fs::write(&input, serde_json::to_vec(&font).unwrap()).unwrap();
    let built = dir.join("built.otf");
    run_ok(
        "build",
        &otfccbuild(),
        &[input.as_os_str(), OsStr::new("-o"), built.as_os_str()],
    );
    let dumped = dir.join("built.json");
    run_ok(
        "dump",
        &otfccdump(),
        &[built.as_os_str(), OsStr::new("-o"), dumped.as_os_str()],
    );
    let font: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&dumped).unwrap()).unwrap();
    font["BASE"].clone()
}

#[test]
fn extents_of_a_script_its_languages_and_features_survive() {
    let base = serde_json::json!({
        "horizontal": {
            "latn": {
                "defaultBaseline": "romn",
                "baselines": { "ideo": -120, "romn": 0 },
                "minMax": {
                    "min": -250,
                    "max": 900,
                    "features": {
                        "smcp": { "min": -200, "max": 700 },
                        "titl": { "max": 1000 }
                    }
                },
                "languages": {
                    "TRK ": { "min": -260, "max": 950 },
                    "VIT ": {
                        "max": 1100,
                        "features": { "c2sc": { "min": -10 } }
                    }
                }
            },
            "hani": {
                "defaultBaseline": "ideo",
                "baselines": { "ideo": -120, "romn": 0 }
            }
        }
    });
    assert_eq!(build_and_dump("script", &base), base);
}

#[test]
fn an_axis_with_extents_and_no_baselines_survives() {
    let base = serde_json::json!({
        "horizontal": {
            "hani": {
                "defaultBaseline": "ideo",
                "baselines": { "ideo": -120, "romn": 0 }
            }
        },
        "vertical": {
            "latn": {
                "baselines": {},
                "minMax": { "min": -50, "max": 1050 }
            }
        }
    });
    assert_eq!(build_and_dump("axis", &base), base);
}
