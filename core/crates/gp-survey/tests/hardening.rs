//! Hardening regressions for survey tools (2026-12-14): unit consistency,
//! refusal boundaries, and edge cases found by review.

use gp_survey::REGISTRY;
use serde_json::Value;

fn call(id: &str, input: &str) -> Value {
    serde_json::from_str(&REGISTRY.invoke(id, input)).expect("envelope is JSON")
}

fn num(r: &Value, path: &str) -> f64 {
    path.split('.')
        .fold(r, |v, k| &v[k])
        .as_f64()
        .unwrap_or_else(|| panic!("{path} missing in {r}"))
}

fn text<'a>(r: &'a Value, path: &str) -> &'a str {
    path.split('.')
        .fold(r, |v, k| &v[k])
        .as_str()
        .unwrap_or_else(|| panic!("{path} missing in {r}"))
}

#[test]
fn survey_foot_volumes_stay_in_survey_feet() {
    // A cone 20 by 12 US survey feet holds π·20²·12/3 cubic US survey feet,
    // not that many international cubic feet.
    let cone = call(
        "survey.earthwork.solid-volume",
        r#"{"shape":"cone","radius":"20 ftUS","height":"12 ftUS"}"#,
    );
    assert_eq!(cone["ok"], true, "{cone}");
    assert_eq!(text(&cone, "result.volume.unit"), "ftUS3", "{cone}");
    let want = std::f64::consts::PI * 400.0 * 12.0 / 3.0;
    assert!((num(&cone, "result.volume.value") - want).abs() < 1e-9 * want);
    assert_eq!(text(&cone, "result.height_used.unit"), "ftUS");
    // The cubic yards are international, and the same either way to 4 ppm.
    let intl = call(
        "survey.earthwork.solid-volume",
        r#"{"shape":"cone","radius":"20 ft","height":"12 ft"}"#,
    );
    assert_eq!(text(&intl, "result.volume.unit"), "ft3");
    let ratio = num(&cone, "result.cubic_yards.value") / num(&intl, "result.cubic_yards.value");
    let k = (1200.0 / 3937.0) / 0.3048;
    assert!((ratio - k * k * k).abs() < 1e-12, "{ratio}");

    // A prism's area in survey square feet times a survey-foot height.
    let prism = call(
        "survey.earthwork.solid-volume",
        r#"{"shape":"prism","base_area":"150 ftUS2","height":"10 ftUS"}"#,
    );
    assert_eq!(text(&prism, "result.volume.unit"), "ftUS3", "{prism}");
    assert!((num(&prism, "result.volume.value") - 1500.0).abs() < 1e-9);

    let base = r#"[{"easting":"0 ftUS","northing":"0 ftUS","elevation":"100 ftUS"},{"easting":"50 ftUS","northing":"0 ftUS","elevation":"100 ftUS"},{"easting":"50 ftUS","northing":"50 ftUS","elevation":"100 ftUS"},{"easting":"0 ftUS","northing":"50 ftUS","elevation":"100 ftUS"}]"#;
    let pile = call(
        "survey.earthwork.stockpile",
        &format!(
            r#"{{"base":{base},"surface":[{{"easting":"25 ftUS","northing":"25 ftUS","elevation":"110 ftUS"}}]}}"#
        ),
    );
    assert_eq!(pile["ok"], true, "{pile}");
    assert_eq!(text(&pile, "result.volume.unit"), "ftUS3", "{pile}");
    assert!((num(&pile, "result.volume.value") - 2500.0 * 10.0 / 3.0).abs() < 1e-6);
    assert_eq!(text(&pile, "result.base_area.unit"), "ftUS2", "{pile}");
    assert!((num(&pile, "result.base_area.value") - 2500.0).abs() < 1e-6);
}

#[test]
fn survey_foot_grid_volumes_stay_in_survey_feet() {
    let grid = r#""existing":[{"elevations":"102.0, 101.5, 101.0"},{"elevations":"101.2, 100.6, 100.2"},{"elevations":"100.4, 99.8, 99.2"}]"#;
    for id in [
        "survey.earthwork.borrow-pit",
        "survey.earthwork.four-point-average",
    ] {
        let us = call(
            id,
            &format!(r#"{{{grid},"cell_size":"25 ftUS","finished_grade":"100 ftUS"}}"#),
        );
        let ft = call(
            id,
            &format!(r#"{{{grid},"cell_size":"25 ft","finished_grade":"100 ft"}}"#),
        );
        assert_eq!(us["ok"], true, "{us}");
        assert_eq!(text(&us, "result.net_volume.unit"), "ftUS3", "{id}: {us}");
        assert_eq!(text(&ft, "result.net_volume.unit"), "ft3", "{id}");
        // The same numbers, each in its own foot.
        for k in ["net_volume", "cut_volume", "fill_volume"] {
            let (a, b) = (
                num(&us, &format!("result.{k}.value")),
                num(&ft, &format!("result.{k}.value")),
            );
            assert!(
                (a - b).abs() < 1e-9 * b.abs().max(1.0),
                "{id} {k}: {a} vs {b}"
            );
        }
    }
}

#[test]
fn prism_area_and_height_in_different_feet_are_refused() {
    // The 2 ppm trap: the lengths are checked for mixed feet, and the
    // prism's area must be too.
    for input in [
        r#"{"shape":"prism","base_area":"150 ft2","height":"10 ftUS"}"#,
        r#"{"shape":"prism","base_area":"150 ftUS2","height":"10 ft"}"#,
        r#"{"shape":"prism","base_area":"1 acUS","height":"10 ft"}"#,
    ] {
        let r = call("survey.earthwork.solid-volume", input);
        assert_eq!(r["error"]["code"], "UNIT_MISMATCH", "{input}: {r}");
    }
    let ok = call(
        "survey.earthwork.solid-volume",
        r#"{"shape":"prism","base_area":"10 m2","height":"10 ftUS"}"#,
    );
    assert_eq!(ok["ok"], true, "{ok}");
}

#[test]
fn spirals_refuse_angles_over_thirty_degrees() {
    // θs = Ls / 2R. 1000 / 1910 is 29.998°, accepted; 1000 / 1909.2 is 30.01°,
    // refused at the spiral length even though Δ leaves room for an arc.
    for id in ["survey.curves.spiral", "survey.curves.spiral-curve-spiral"] {
        let under = call(
            id,
            r#"{"spiral_length":"1000 ft","radius":"955 ft","delta":"75 deg","pi_station":"500+00"}"#,
        );
        assert_eq!(under["ok"], true, "{id}: {under}");
        let over = call(
            id,
            r#"{"spiral_length":"1000 ft","radius":"954.6 ft","delta":"75 deg","pi_station":"500+00"}"#,
        );
        assert_eq!(over["error"]["code"], "INVALID_INPUT", "{id}: {over}");
        assert_eq!(over["error"]["field"], "/spiral_length", "{id}: {over}");
        assert!(
            over["error"]["message"].as_str().unwrap().contains("30°"),
            "{over}"
        );
    }
}
