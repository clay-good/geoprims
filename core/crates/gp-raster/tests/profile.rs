//! The elevation profile: the spec's sampling-density scenario and what the
//! profile must do under moves that change the grid or the path in known ways.

use gp_raster::REGISTRY;
use serde_json::{Value, json};

fn rows(z: &[Vec<f64>]) -> Value {
    z.iter()
        .map(|r| {
            let s: Vec<String> = r.iter().map(f64::to_string).collect();
            json!({"row": s.join(", ")})
        })
        .collect()
}

fn call(input: Value) -> Value {
    serde_json::from_str(&REGISTRY.invoke("raster.terrain.profile", &input.to_string())).unwrap()
}

fn run(input: Value) -> Value {
    let r = call(input);
    assert_eq!(r["ok"], true, "{r}");
    r["result"].clone()
}

fn num(r: &Value, k: &str) -> f64 {
    r[k]["value"].as_f64().or(r[k].as_f64()).unwrap()
}

/// A smooth hill with some texture, `h` by `w`.
fn hill(h: usize, w: usize) -> Vec<Vec<f64>> {
    (0..h)
        .map(|i| {
            (0..w)
                .map(|j| {
                    let (x, y) = (j as f64 / w as f64, i as f64 / h as f64);
                    let v = 1500.0
                        + 300.0 * (-((x - 0.5).powi(2) + (y - 0.4).powi(2)) * 8.0).exp()
                        + 7.0 * ((i * 7 + j * 3) as f64).sin();
                    (v * 100.0).round() / 100.0
                })
                .collect()
        })
        .collect()
}

#[test]
fn sampling_density_scenario() {
    // A 10 km profile on a 30 m grid: at least 335 samples, 334 intervals of
    // 30 m or less. The grid is GLO-30's spacing as a meter grid; the path
    // runs 10 km corner to corner across it.
    let z = hill(300, 300);
    let d = 1.0 + 10_000.0 / 30.0 / 2f64.sqrt();
    let r = run(json!({
        "elevations": rows(&z),
        "cell_size": "30 m",
        "path": [{"row": 1, "column": 1}, {"row": d, "column": d}],
    }));
    assert!((num(&r, "length") - 10.0).abs() < 1e-9);
    assert_eq!(num(&r, "samples"), 335.0);
    assert!(num(&r, "spacing_used") <= 30.0);
    let p = r["profile"].as_array().unwrap();
    assert_eq!(p.len(), 335);
    for w in p.windows(2) {
        let ds = num(&w[1], "distance") - num(&w[0], "distance");
        assert!(ds > 0.0 && ds <= 0.030 + 1e-12, "{ds} km");
    }

    // On real GLO-30 heights: the 150 by 150 crop of Copernicus DEM GLO-30
    // the hydrology tests carry (N39 W106, warped to 30 m UTM cells). A
    // diagonal and then a run north make 10 km.
    let fx: Value =
        serde_json::from_str(include_str!("data/hydrology_streams_glo30.json")).unwrap();
    let crop: Vec<Value> = fx["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| json!({"row": r}))
        .collect();
    let diag = 149.0 * 30.0 * 2f64.sqrt();
    let north = (10_000.0 - diag) / 30.0;
    let r = run(json!({
        "elevations": crop,
        "cell_size": "30 m",
        "path": [{"row": 1, "column": 1}, {"row": 150, "column": 150}, {"row": 150.0 - north, "column": 150}],
    }));
    assert!((num(&r, "length") - 10.0).abs() < 1e-9);
    assert_eq!(num(&r, "samples"), 335.0);
    assert!(num(&r, "spacing_used") <= 30.0);
    assert_eq!(num(&r, "no_data_samples"), 0.0);

    // The same on a one-arc-second geographic grid, GLO-30's own layout: the
    // east-west step at 40 N is about 23.7 m, so a 10 km diagonal needs more.
    let z = hill(300, 300);
    let r = run(json!({
        "elevations": rows(&z),
        "cell_degrees": 1.0 / 3600.0,
        "north_west_lat": 40.0,
        "north_west_lon": -105.0,
        "path": [{"lat": 39.995, "lon": -104.9995}, {"lat": 39.9255, "lon": -104.9385}],
    }));
    let len = num(&r, "length");
    assert!(len > 9.0, "{len} km");
    assert!(num(&r, "samples") >= (len * 1000.0 / 30.0).ceil() + 1.0);
    assert!(num(&r, "spacing_used") <= 23.8);
}

#[test]
fn profile_invariants() {
    let z = hill(20, 25);
    let base = json!({
        "elevations": rows(&z),
        "cell_size": "10 m",
        "path": [{"row": 2, "column": 2}, {"row": 15.5, "column": 20}, {"row": 19, "column": 4.25}],
    });
    let r = run(base.clone());
    let p = r["profile"].as_array().unwrap();
    let el: Vec<f64> = p.iter().map(|s| num(s, "elevation")).collect();

    // Climb less drop is the last elevation less the first.
    let net = num(&r, "ascent") - num(&r, "descent");
    assert!((net - (el[el.len() - 1] - el[0])).abs() < 1e-9);
    // The lowest and highest are samples, and bound every sample.
    for e in &el {
        assert!(*e >= num(&r, "lowest") && *e <= num(&r, "highest"));
    }

    // Reversing the path swaps climb and drop and mirrors the distances.
    let mut rev = base.clone();
    let path: Vec<Value> = base["path"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .cloned()
        .collect();
    rev["path"] = json!(path);
    let b = run(rev);
    assert!((num(&b, "ascent") - num(&r, "descent")).abs() < 1e-9);
    assert!((num(&b, "descent") - num(&r, "ascent")).abs() < 1e-9);
    assert!((num(&b, "length") - num(&r, "length")).abs() < 1e-12);
    assert!((num(&b, "max_grade") - num(&r, "max_grade")).abs() < 1e-9);

    // Adding a constant moves the levels and leaves climb, drop, and grade.
    let up: Vec<Vec<f64>> = z
        .iter()
        .map(|r| r.iter().map(|v| v + 250.0).collect())
        .collect();
    let mut lifted = base.clone();
    lifted["elevations"] = rows(&up);
    let u = run(lifted);
    for k in ["lowest", "highest"] {
        assert!((num(&u, k) - num(&r, k) - 250.0).abs() < 1e-9, "{k}");
    }
    for k in ["ascent", "descent", "max_grade"] {
        assert!((num(&u, k) - num(&r, k)).abs() < 1e-9, "{k}");
    }

    // On a plane, bilinear sampling is exact: every sample lies on it.
    let plane: Vec<Vec<f64>> = (0..10)
        .map(|i| {
            (0..10)
                .map(|j| 100.0 + 0.5 * i as f64 - 1.25 * j as f64)
                .collect()
        })
        .collect();
    let r = run(json!({
        "elevations": rows(&plane),
        "cell_size": "5 m",
        "path": [{"row": 1.3, "column": 9.7}, {"row": 8.2, "column": 1.1}],
    }));
    let l = num(&r, "length");
    for s in r["profile"].as_array().unwrap() {
        let t = num(s, "distance") / l;
        let (i, j) = (0.3 + 6.9 * t, 8.7 - 8.6 * t);
        assert!((num(s, "elevation") - (100.0 + 0.5 * i - 1.25 * j)).abs() < 1e-9);
    }

    // The bulge raises the middle by L² / (8 Re) and leaves both ends.
    let mut b = base.clone();
    b["earth_bulge"] = json!("yes");
    b["k"] = json!(0.25);
    let g = run(b);
    let l = num(&g, "length") * 1000.0;
    let re = 6_371_000.0 / 0.75;
    assert!((num(&g, "max_bulge") - l * l / (8.0 * re)).abs() < 1e-12);
    let gp = g["profile"].as_array().unwrap();
    assert_eq!(num(&gp[0], "with_bulge"), num(&gp[0], "elevation"));
    let last = &gp[gp.len() - 1];
    assert!((num(last, "with_bulge") - num(last, "elevation")).abs() < 1e-9);
}

#[test]
fn profile_refusals() {
    let z = hill(5, 5);
    let err = |input: Value| {
        let r = call(input);
        assert_eq!(r["ok"], false, "{r}");
        (
            r["error"]["code"].as_str().unwrap().to_owned(),
            r["error"]["field"].as_str().unwrap_or("").to_owned(),
        )
    };
    // A path off the grid.
    assert_eq!(
        err(
            json!({"elevations": rows(&z), "cell_size": "10 m", "path": [{"row": 1, "column": 1}, {"row": 6, "column": 1}]})
        ),
        ("OUT_OF_DOMAIN".into(), "/path/1/row".into())
    );
    // A spacing coarser than the grid.
    assert_eq!(
        err(
            json!({"elevations": rows(&z), "cell_size": "10 m", "spacing": "11 m", "path": [{"row": 1, "column": 1}, {"row": 5, "column": 5}]})
        ),
        ("INVALID_INPUT".into(), "/spacing".into())
    );
    // Latitude and longitude on a meter grid.
    assert_eq!(
        err(
            json!({"elevations": rows(&z), "cell_size": "10 m", "path": [{"lat": 40, "lon": -105}, {"row": 5, "column": 5}]})
        ),
        ("INVALID_INPUT".into(), "/path/0".into())
    );
    // A repeated point.
    assert_eq!(
        err(
            json!({"elevations": rows(&z), "cell_size": "10 m", "path": [{"row": 2, "column": 2}, {"row": 2, "column": 2}]})
        ),
        ("INVALID_INPUT".into(), "/path/1".into())
    );
    // Too many samples.
    assert_eq!(
        err(
            json!({"elevations": rows(&z), "cell_size": "10 m", "spacing": "0.001 m", "path": [{"row": 1, "column": 1}, {"row": 5, "column": 5}]})
        ),
        ("LIMIT_EXCEEDED".into(), "/path".into())
    );
    // A geographic point outside the grid.
    assert_eq!(
        err(
            json!({"elevations": rows(&z), "cell_degrees": 0.001, "north_west_lat": 40, "north_west_lon": -105, "path": [{"lat": 40.001, "lon": -105}, {"lat": 39.998, "lon": -104.998}]})
        ),
        ("OUT_OF_DOMAIN".into(), "/path/0".into())
    );
}

#[test]
fn no_data_gaps_are_left_out() {
    let mut z = hill(6, 6);
    z[3][3] = -9999.0;
    let r = run(json!({
        "elevations": rows(&z),
        "cell_size": "10 m",
        "no_data": -9999,
        "path": [{"row": 1, "column": 1}, {"row": 6, "column": 6}],
    }));
    assert!(num(&r, "no_data_samples") > 0.0);
    let warn = call(json!({
        "elevations": rows(&z),
        "cell_size": "10 m",
        "no_data": -9999,
        "path": [{"row": 1, "column": 1}, {"row": 6, "column": 6}],
    }));
    assert!(
        warn["meta"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "PROFILE_NO_DATA")
    );
    // Exactly on a grid line beside the gap, a sample still reads.
    let r = run(json!({
        "elevations": rows(&z),
        "cell_size": "10 m",
        "no_data": -9999,
        "path": [{"row": 3, "column": 1}, {"row": 3, "column": 6}],
    }));
    assert_eq!(num(&r, "no_data_samples"), 0.0);
}
