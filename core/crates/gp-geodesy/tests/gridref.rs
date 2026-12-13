//! Grid references: the grid-references spec scenarios for USNG, Maidenhead,
//! GARS, and GEOREF.

use gp_geodesy::REGISTRY;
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

#[test]
fn usng_space_delimited_and_truncated() {
    // grid-references "Space-delimited output".
    let r = call(
        "geodesy.grid-ref.usng-forward",
        r#"{"lat":40.446111,"lon":-79.982222}"#,
    );
    assert_eq!(r["result"]["usng"], "17T NE 86309 77770", "{r}");
    // A truncated local reference needs its grid zone, and then names a 100 m square.
    let t = call(
        "geodesy.grid-ref.usng-inverse",
        r#"{"usng":"NE 863 777","zone":"17T"}"#,
    );
    assert_eq!(num(&t, "result.square_size.value"), 100.0);
    let full = call(
        "geodesy.grid-ref.usng-inverse",
        r#"{"usng":"17T NE 863 777"}"#,
    );
    assert_eq!(t["result"], full["result"]);
    assert_eq!(
        call("geodesy.grid-ref.usng-inverse", r#"{"usng":"NE 863 777"}"#)["error"]["field"],
        "/zone"
    );
}

#[test]
fn maidenhead_scenarios() {
    // "Six-character locator".
    let r = call(
        "geodesy.grid-ref.maidenhead-forward",
        r#"{"lat":40.446111,"lon":-79.982222,"precision":"6"}"#,
    );
    assert_eq!(r["result"]["locator"], "FN00ak");
    // "Edge clamp": latitude 90 lands in field row R and decodes to the northernmost cell.
    let n = call(
        "geodesy.grid-ref.maidenhead-forward",
        r#"{"lat":90,"lon":180,"precision":"4"}"#,
    );
    let loc = n["result"]["locator"].as_str().unwrap();
    assert_eq!(&loc[1..2], "R");
    assert_eq!(loc, "RR99");
    let back = call(
        "geodesy.grid-ref.maidenhead-inverse",
        &format!(r#"{{"locator":"{loc}"}}"#),
    );
    assert_eq!(num(&back, "result.north.value"), 90.0);
    assert_eq!(num(&back, "result.east.value"), 180.0);
    // Case-insensitive input, conventional case output.
    let mixed = call(
        "geodesy.grid-ref.maidenhead-inverse",
        r#"{"locator":"fn00AK"}"#,
    );
    assert_eq!(
        mixed["result"],
        call(
            "geodesy.grid-ref.maidenhead-inverse",
            r#"{"locator":"FN00ak"}"#
        )["result"]
    );
}

#[test]
fn gars_keypad_and_georef() {
    // "GARS keypad": 3 digits, 2 letters, quadrant digit, keypad digit, and the bounds.
    let r = call(
        "geodesy.grid-ref.gars-forward",
        r#"{"lat":40.446111,"lon":-79.982222}"#,
    );
    let g = r["result"]["gars"].as_str().unwrap();
    assert_eq!(g.len(), 7);
    assert!(
        g[..3].chars().all(|c| c.is_ascii_digit())
            && g[3..5].chars().all(|c| c.is_ascii_uppercase())
    );
    assert!(g[5..].chars().all(|c| c.is_ascii_digit()));
    let size = num(&r, "result.north.value") - num(&r, "result.south.value");
    assert!((size - 5.0 / 60.0).abs() < 1e-12);
    assert!(
        num(&r, "result.south.value") <= 40.446111 && 40.446111 < num(&r, "result.north.value")
    );
    assert_eq!(
        call(
            "geodesy.grid-ref.gars-forward",
            r#"{"lat":57.64911,"lon":10.40744}"#
        )["result"]["gars"],
        "381NH45"
    );
    let geo = call(
        "geodesy.grid-ref.georef-forward",
        r#"{"lat":57.64911,"lon":10.40744}"#,
    );
    assert_eq!(geo["result"]["georef"], "NKLN2438");
    let t = call(
        "geodesy.grid-ref.georef-forward",
        r#"{"lat":57.64911,"lon":10.40744,"precision":"15deg"}"#,
    );
    assert_eq!(t["result"]["georef"], "NK");
    // 180° E is 180° W: tile A.
    assert_eq!(
        call(
            "geodesy.grid-ref.georef-forward",
            r#"{"lat":0,"lon":180,"precision":"1deg"}"#
        )["result"]["georef"],
        "AGAA"
    );
}

#[test]
fn grid_reference_invariants() {
    // For GARS, GEOREF, and Maidenhead at every precision: the decoded cell
    // holds the point, its center encodes back to the same code, and each
    // finer cell lies inside the coarser one. For USNG: the reference's
    // square holds the point, and its center encodes back to it.
    let mut seed: u64 = 5;
    let mut rnd = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let systems: [(&str, &str, &str, &[&str]); 3] = [
        ("gars", "gars", "gars", &["30min", "15min", "5min"]),
        (
            "georef",
            "georef",
            "georef",
            &[
                "15deg",
                "1deg",
                "1min",
                "0.1min",
                "0.01min",
                "0.001min",
                "0.0001min",
            ],
        ),
        (
            "maidenhead",
            "locator",
            "locator",
            &["2", "4", "6", "8", "10"],
        ),
    ];
    for _ in 0..300 {
        let (lat, lon) = (rnd() * 179.8 - 89.9, rnd() * 359.8 - 179.9);
        for (sys, out, field, precs) in systems {
            let mut outer: Option<[f64; 4]> = None;
            for p in precs {
                let f = call(
                    &format!("geodesy.grid-ref.{sys}-forward"),
                    &serde_json::json!({"lat": lat, "lon": lon, "precision": p}).to_string(),
                );
                let code = f["result"][out].as_str().unwrap().to_owned();
                let inv = format!("geodesy.grid-ref.{sys}-inverse");
                let d = call(&inv, &serde_json::json!({ field: code }).to_string());
                let (s, w) = (num(&d, "result.south.value"), num(&d, "result.west.value"));
                let (clat, clon) = (num(&d, "result.lat.value"), num(&d, "result.lon.value"));
                let (n, e) = (2.0 * clat - s, 2.0 * clon - w);
                assert!(
                    s <= lat && lat <= n && w <= lon && lon <= e,
                    "{code} does not hold {lat},{lon}"
                );
                let back = call(
                    &format!("geodesy.grid-ref.{sys}-forward"),
                    &serde_json::json!({"lat": clat, "lon": clon, "precision": p}).to_string(),
                );
                assert!(
                    back["result"][out]
                        .as_str()
                        .unwrap()
                        .eq_ignore_ascii_case(&code),
                    "{code}"
                );
                if let Some([os, ow, on, oe]) = outer {
                    let eps = 1e-12;
                    assert!(
                        s >= os - eps && w >= ow - eps && n <= on + eps && e <= oe + eps,
                        "{code} escapes its parent"
                    );
                }
                outer = Some([s, w, n, e]);
            }
        }
        if lat.abs() < 80.0 {
            for p in ["10km", "1km", "100m", "10m", "1m"] {
                let f = call(
                    "geodesy.grid-ref.usng-forward",
                    &serde_json::json!({"lat": lat, "lon": lon, "precision": p}).to_string(),
                );
                let u = f["result"]["usng"].as_str().unwrap().to_owned();
                let d = call(
                    "geodesy.grid-ref.usng-inverse",
                    &serde_json::json!({"usng": u}).to_string(),
                );
                let size = num(&d, "result.square_size.value");
                // The point is within one square diagonal of the square's corner.
                let (dy, dx) = (
                    (num(&d, "result.corner_lat.value") - lat) * 111_320.0,
                    (num(&d, "result.corner_lon.value") - lon) * 111_320.0 * lat.to_radians().cos(),
                );
                assert!(
                    dy.hypot(dx) <= size * 1.5 + 0.01,
                    "{u}: {} m from {lat},{lon}",
                    dy.hypot(dx)
                );
                let back = call(
                    "geodesy.grid-ref.usng-forward",
                    &serde_json::json!({"lat": num(&d, "result.lat.value"), "lon": num(&d, "result.lon.value"), "precision": p}).to_string(),
                );
                // A square cut by a zone edge can have its center in the next zone.
                let b = back["result"]["usng"].as_str().unwrap();
                assert!(
                    b == u || b.split(' ').next() != u.split(' ').next(),
                    "{u} -> {b}"
                );
            }
        }
    }
}

#[test]
fn itm_round_trips_and_pins_its_origin() {
    // add-international-grids, geodesy/national-grids: ITM is EPSG 2157, a
    // single transverse Mercator zone over the island on ETRS89.
    let places = [
        (53.349806, -6.260247),
        (51.902100, -8.473400),
        (54.596400, -5.930000),
        (55.381400, -7.372500),
        (51.450300, -9.812400),
    ];
    for (lat, lon) in places {
        let f = call(
            "geodesy.grid-ref.itm-forward",
            &format!(r#"{{"lat":{lat},"lon":{lon}}}"#),
        );
        assert!(f["ok"].as_bool().unwrap_or(false), "{f}");
        let (e, n) = (
            f["result"]["easting"]["value"].as_f64().unwrap(),
            f["result"]["northing"]["value"].as_f64().unwrap(),
        );
        let b = call(
            "geodesy.grid-ref.itm-inverse",
            &format!(r#"{{"easting":"{e} m","northing":"{n} m"}}"#),
        );
        assert!(b["ok"].as_bool().unwrap_or(false), "{b}");
        assert!(
            (b["result"]["lat"]["value"].as_f64().unwrap() - lat).abs() < 1e-9,
            "{b}"
        );
        assert!(
            (b["result"]["lon"]["value"].as_f64().unwrap() - lon).abs() < 1e-9,
            "{b}"
        );
        // Both ends report the same convergence and scale factor at the point.
        assert!(
            (f["result"]["convergence"]["value"].as_f64().unwrap()
                - b["result"]["convergence"]["value"].as_f64().unwrap())
            .abs()
                < 1e-9,
            "{f} vs {b}"
        );
    }
    // On the central meridian at the latitude of origin: the false origin,
    // no convergence, and the projection's own scale factor.
    let o = call("geodesy.grid-ref.itm-forward", r#"{"lat":53.5,"lon":-8.0}"#);
    assert!(
        (o["result"]["easting"]["value"].as_f64().unwrap() - 600_000.0).abs() < 1e-6,
        "{o}"
    );
    assert!(
        (o["result"]["northing"]["value"].as_f64().unwrap() - 750_000.0).abs() < 1e-6,
        "{o}"
    );
    assert!(
        o["result"]["convergence"]["value"].as_f64().unwrap().abs() < 1e-12,
        "{o}"
    );
    assert!(
        (o["result"]["scale_factor"].as_f64().unwrap() - 0.999_820).abs() < 1e-12,
        "{o}"
    );

    // The convergence is degrees, and roughly -(lambda - lambda0)*sin(phi):
    // the forward and inverse tools agreeing was not enough, because both
    // converted the series' degrees to degrees again and were 57.3 times too
    // large together.
    for (lat, lon) in places {
        let f = call(
            "geodesy.grid-ref.itm-forward",
            &format!(r#"{{"lat":{lat},"lon":{lon}}}"#),
        );
        let gamma = f["result"]["convergence"]["value"].as_f64().unwrap();
        let rough = (lon - -8.0) * lat.to_radians().sin();
        assert!(
            (gamma - rough).abs() < 0.01,
            "convergence at {lat}, {lon} should be about {rough} degrees, not {gamma}"
        );
    }

    // ITM and the National Grid are different grids: an ITM easting read as a
    // British one lands far away, which is why they are separate tools.
    let dublin = call(
        "geodesy.grid-ref.itm-forward",
        r#"{"lat":53.349806,"lon":-6.260247}"#,
    );
    let e = dublin["result"]["easting"]["value"].as_f64().unwrap();
    assert!(
        e > 700_000.0,
        "ITM eastings near Dublin are past the British grid's reach: {e}"
    );
}

#[test]
fn os_irish_and_itm_references_survive_1000_random_round_trips() {
    // add-international-grids task 4, "1,000 random round trips": seeded
    // points across Great Britain and Ireland through each forward tool and
    // back through its inverse, on the grid's own datum so no datum step is
    // mixed in. A ten-figure reference names a 1 m square: the point must lie
    // in the square forward names, and that square's centre, read back by the
    // inverse, must name the same square. ITM is plain coordinates, so it must
    // come back to the starting point itself.
    let mut seed: u64 = 20_261_213;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let cases = [
        // id stem, datum, latitude span, longitude span: Great Britain, and
        // the island of Ireland for both Irish grids.
        ("bng", Some("OSGB36"), (50.0, 58.5), (-5.5, 1.7)),
        ("irish", Some("TM75"), (51.5, 55.3), (-10.3, -6.0)),
        ("itm", None, (51.5, 55.3), (-10.3, -6.0)),
    ];
    let mut checked = 0;
    for (stem, datum, (lat0, lat1), (lon0, lon1)) in cases {
        for _ in 0..1000 {
            let lat = lat0 + (lat1 - lat0) * next();
            let lon = lon0 + (lon1 - lon0) * next();
            let mut input = serde_json::json!({"lat": lat, "lon": lon});
            if let Some(d) = datum {
                input["datum"] = d.into();
                input["figures"] = 10.into();
            }
            let fwd = call(
                &format!("geodesy.grid-ref.{stem}-forward"),
                &input.to_string(),
            );
            assert_eq!(fwd["ok"], true, "{stem} {lat} {lon}: {fwd}");
            if datum.is_none() {
                let back = call(
                    "geodesy.grid-ref.itm-inverse",
                    &serde_json::json!({
                        "easting": format!("{} m", num(&fwd, "result.easting.value")),
                        "northing": format!("{} m", num(&fwd, "result.northing.value")),
                    })
                    .to_string(),
                );
                assert!(
                    (num(&back, "result.lat.value") - lat).abs() < 1e-9
                        && (num(&back, "result.lon.value") - lon).abs() < 1e-9,
                    "itm {lat} {lon}: {back}"
                );
            } else {
                let r = &fwd["result"];
                let inside = |v: &Value| v["value"].as_f64().unwrap();
                assert!(
                    inside(&r["south"]) <= lat
                        && lat <= inside(&r["north"])
                        && inside(&r["west"]) <= lon
                        && lon <= inside(&r["east"]),
                    "{stem} {lat} {lon} is outside its own square: {fwd}"
                );
                let reference = r["reference"].as_str().unwrap();
                let back = call(
                    &format!("geodesy.grid-ref.{stem}-inverse"),
                    &serde_json::json!({"reference": reference, "datum": datum}).to_string(),
                );
                assert_eq!(back["ok"], true, "{stem} {reference}: {back}");
                let again = call(
                    &format!("geodesy.grid-ref.{stem}-forward"),
                    &serde_json::json!({
                        "lat": num(&back, "result.lat.value"),
                        "lon": num(&back, "result.lon.value"),
                        "datum": datum,
                        "figures": 10,
                    })
                    .to_string(),
                );
                assert_eq!(again["result"]["reference"], reference, "{stem}: {again}");
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 3000);
}
