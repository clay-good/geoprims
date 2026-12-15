//! The national grids: the invariants each country's transformation has to
//! hold, beside the golden vectors. The issuers' own published examples, with
//! every intermediate they print, are in `gp-geo`'s tests, next to the math.

use gp_grids::REGISTRY;
use serde_json::Value;

#[test]
fn the_nzgd2000_grid_round_trips_and_moves_new_zealand_north_east() {
    // add-international-grids, geodesy/national-grids: NZGD1949 to NZGD2000
    // by LINZ's distortion grid, read from the committed package.
    gp_base::assets::put(
        "nzgd2000-grid@0005/nzgd2kgrid0005.grid",
        &std::fs::read(format!(
            "{}/../../../assets/data/nzgd2000-grid/0005/nzgd2kgrid0005.grid",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    );
    let call = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.datum.nzgd2000", &input.to_string()))
            .unwrap()
    };
    for (lat, lon) in [
        (-36.85, 174.76),
        (-41.28, 174.78),
        (-43.53, 172.64),
        (-45.87, 170.50),
        (-46.41, 168.35),
    ] {
        let f = call(serde_json::json!({"lat": lat, "lon": lon}));
        assert_eq!(f["ok"], true, "{f}");
        let (a, b) = (
            f["result"]["lat"]["value"].as_f64().unwrap(),
            f["result"]["lon"]["value"].as_f64().unwrap(),
        );
        // NZGD2000 sits north and east of NZGD1949; at the twenty vector
        // places from Cape Reinga to Stewart Island the move is 174 to 203 m.
        let shift = f["result"]["shift"]["value"].as_f64().unwrap();
        assert!((165.0..210.0).contains(&shift), "{shift} m at {lat}, {lon}");
        assert!(a > lat && b > lon, "north and east: {f}");
        // And the reverse lands back on the NZGD1949 point.
        let r = call(serde_json::json!({"lat": a, "lon": b, "direction": "to-nzgd1949"}));
        assert_eq!(r["ok"], true, "{r}");
        assert!(
            (r["result"]["lat"]["value"].as_f64().unwrap() - lat).abs() < 1e-11,
            "{r}"
        );
        assert!(
            (r["result"]["lon"]["value"].as_f64().unwrap() - lon).abs() < 1e-11,
            "{r}"
        );
    }
    // Outside the grid there is no answer.
    let r = call(serde_json::json!({"lat": -44.0, "lon": -176.5}));
    assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{r}");
    let r = call(serde_json::json!({"lat": -33.0, "lon": 172.0}));
    assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{r}");
}

#[test]
fn rdnaptrans_round_trips_and_its_factors_behave() {
    // add-international-grids, geodesy/national-grids: RDNAPTRANS2018, read
    // from the committed packages.
    for g in ["rdtrans2018", "nlgeo2018"] {
        gp_base::assets::put(
            &format!("rdnaptrans@2018/{g}.grid"),
            &std::fs::read(format!(
                "{}/../../../assets/data/rdnaptrans/2018/{g}.grid",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap(),
        );
    }
    let fwd = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.datum.rdnaptrans", &input.to_string()))
            .unwrap()
    };
    let inv = |input: serde_json::Value| -> Value {
        serde_json::from_str(
            &REGISTRY.invoke("geodesy.datum.rdnaptrans-inverse", &input.to_string()),
        )
        .unwrap()
    };
    let num = |v: &Value, path: [&str; 2]| v["result"][path[0]][path[1]].as_f64().unwrap();
    // The central point of the projection, Amersfoort, is the false origin.
    let c = fwd(serde_json::json!({
        "lat": 52.0 + 9.0 / 60.0 + 22.178 / 3600.0,
        "lon": 5.0 + 23.0 / 60.0 + 15.5 / 3600.0,
        "height": "43 m",
    }));
    assert_eq!(c["ok"], true, "{c}");
    // The correction grid moves the point about 100 m before it is projected,
    // so the answer is near the false origin, not on it.
    assert!(
        (num(&c, ["easting", "value"]) - 155_000.0).abs() < 200.0
            && (num(&c, ["northing", "value"]) - 463_000.0).abs() < 200.0,
        "{c}"
    );
    assert!(
        (c["result"]["scale_factor"].as_f64().unwrap() - 0.999_907_9).abs() < 1e-7,
        "the scale at the central point is the projection's own: {c}"
    );
    assert!(
        num(&c, ["convergence", "value"]).abs() < 0.01,
        "grid north is true north at the central point: {c}"
    );

    for (lat, lon, h) in [
        (52.373_056_f64, 4.892_778_f64, 45.0_f64),
        (51.909_400, 4.486_800, 43.5),
        (53.219_400, 6.568_100, 45.5),
        (50.848_900, 5.688_900, 92.0),
        (52.223_300, 6.890_000, 48.0),
        (51.498_900, 3.613_100, 41.0),
    ] {
        let f = fwd(serde_json::json!({"lat": lat, "lon": lon, "height": format!("{h} m")}));
        assert_eq!(f["ok"], true, "{f}");
        let (x, y) = (
            num(&f, ["easting", "value"]),
            num(&f, ["northing", "value"]),
        );
        // RD puts the whole country in the first quadrant, under 300 km east
        // and between 300 and 620 km north.
        assert!((0.0..300_000.0).contains(&x), "{x} at {lat}, {lon}");
        assert!((300_000.0..620_000.0).contains(&y), "{y} at {lat}, {lon}");
        // NLGEO2018 is 39 to 49 m over its whole grid, and H = h − N.
        let n = num(&f, ["geoid_height", "value"]);
        assert!((39.0..49.0).contains(&n), "quasi-geoid {n} at {lat}, {lon}");
        assert!(
            (num(&f, ["nap_height", "value"]) - (h - n)).abs() < 1e-9,
            "H = h − N: {f}"
        );
        // Grid north leans the way the meridian does: east of the central
        // meridian the convergence is positive, west of it negative, and it
        // is small, under 2.5° anywhere the grids reach. A convergence in the
        // wrong units would be 57 times this.
        let conv = num(&f, ["convergence", "value"]);
        let lon0 = 5.0_f64 + 23.0 / 60.0 + 15.5 / 3600.0;
        assert!(conv.abs() < 2.5, "convergence {conv} at {lat}, {lon}");
        assert!(
            conv.signum() == (lon - lon0).signum(),
            "convergence {conv} at {lon} against the central meridian {lon0}"
        );
        // Roughly (λ − λ₀) sin φ, the spherical value, within a tenth.
        let about = (lon - lon0) * lat.to_radians().sin();
        assert!(
            (conv - about).abs() < 0.1,
            "convergence {conv} against {about}"
        );
        // The scale factor stays near unity over the country.
        let k = f["result"]["scale_factor"].as_f64().unwrap();
        assert!((0.9999..1.0004).contains(&k), "scale {k} at {lat}, {lon}");

        // And back: the same point, to a nanodegree and a tenth of a millimetre.
        let r = inv(serde_json::json!({
            "easting": format!("{x} m"),
            "northing": format!("{y} m"),
            "nap_height": format!("{} m", h - n),
        }));
        assert_eq!(r["ok"], true, "{r}");
        assert!((num(&r, ["lat", "value"]) - lat).abs() < 1e-9, "{r}");
        assert!((num(&r, ["lon", "value"]) - lon).abs() < 1e-9, "{r}");
        assert!((num(&r, ["height", "value"]) - h).abs() < 1e-4, "{r}");
        // The two tools report the same factors at the same point.
        assert!(
            (num(&r, ["convergence", "value"]) - conv).abs() < 1e-9,
            "{r}"
        );
    }

    // Outside the grids there is no answer, on any side.
    for (lat, lon) in [
        (48.858_200, 2.294_500),
        (53.550_000, 9.993_000),
        (51.034_800, 1.900_000),
        (49.950_000, 5.000_000),
        (56.100_000, 5.000_000),
    ] {
        let f = fwd(serde_json::json!({"lat": lat, "lon": lon, "height": "43 m"}));
        assert_eq!(f["error"]["code"], "OUT_OF_DOMAIN", "{lat}, {lon}: {f}");
    }
    let r = inv(serde_json::json!({
        "easting": "1500000 m", "northing": "463000 m", "nap_height": "0 m",
    }));
    assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{r}");
}

#[test]
fn chenyx06_removes_the_swiss_distortion_and_round_trips() {
    // add-international-grids, geodesy/national-grids: LV03 to LV95 by
    // swisstopo's CHENyx06, read from the committed package.
    gp_base::assets::put(
        "chenyx06@2009/chenyx06a.grid",
        &std::fs::read(format!(
            "{}/../../../assets/data/chenyx06/2009/chenyx06a.grid",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    );
    let call = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.datum.chenyx06", &input.to_string()))
            .unwrap()
    };
    let num = |v: &Value, path: [&str; 2]| v["result"][path[0]][path[1]].as_f64().unwrap();
    for (e03, n03) in [
        (600_421.0_f64, 199_498.0_f64),
        (683_206.0, 248_234.0),
        (500_675.0, 117_769.0),
        (717_252.0, 96_025.0),
        (745_509.0, 254_309.0),
        (624_222.0, 97_277.0),
    ] {
        let f = call(serde_json::json!({
            "easting": format!("{e03} m"), "northing": format!("{n03} m"),
        }));
        assert_eq!(f["ok"], true, "{f}");
        let (e, n) = (
            num(&f, ["easting", "value"]),
            num(&f, ["northing", "value"]),
        );
        // LV95 is LV03 plus a round 2,000 km and the distortion, which
        // swisstopo puts at up to 1.6 m and is never zero.
        let (de, dn) = (
            num(&f, ["east_shift", "value"]),
            num(&f, ["north_shift", "value"]),
        );
        assert!(
            (e - (e03 + 2_000_000.0) - de).abs() < 1e-9,
            "the shift is the difference: {f}"
        );
        assert!(
            (n - (n03 + 1_000_000.0) - dn).abs() < 1e-9,
            "the shift is the difference: {f}"
        );
        let shift = num(&f, ["shift", "value"]);
        assert!((shift - de.hypot(dn)).abs() < 1e-9, "{f}");
        assert!(
            (0.01..1.7).contains(&shift),
            "{shift} m of distortion at {e03}, {n03}"
        );
        // And the reverse lands back on the LV03 point, to a tenth of a
        // millimetre.
        let r = call(serde_json::json!({
            "easting": format!("{e} m"), "northing": format!("{n} m"), "direction": "to-lv03",
        }));
        assert_eq!(r["ok"], true, "{r}");
        assert!((num(&r, ["easting", "value"]) - e03).abs() < 1e-4, "{r}");
        assert!((num(&r, ["northing", "value"]) - n03).abs() < 1e-4, "{r}");
        // Both directions report the same distortion, LV03 to LV95.
        assert!((num(&r, ["east_shift", "value"]) - de).abs() < 1e-6, "{r}");
        assert!((num(&r, ["north_shift", "value"]) - dn).abs() < 1e-6, "{r}");
    }
    // Outside the grid there is no answer.
    for (e, n) in [(530_000.0, -40_000.0), (1_000_000.0, 300_000.0)] {
        let f =
            call(serde_json::json!({"easting": format!("{e} m"), "northing": format!("{n} m")}));
        assert_eq!(f["error"]["code"], "OUT_OF_DOMAIN", "{e}, {n}: {f}");
    }
}

#[test]
fn beta2007_crosses_the_german_grids_and_picks_its_zones() {
    // add-international-grids, geodesy/national-grids: DHDN Gauss-Krüger to
    // ETRS89 UTM by AdV's BeTA2007, read from the committed package.
    gp_base::assets::put(
        "beta2007@2009/beta2007.grid",
        &std::fs::read(format!(
            "{}/../../../assets/data/beta2007/2009/beta2007.grid",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    );
    let fwd = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.datum.beta2007", &input.to_string()))
            .unwrap()
    };
    let inv = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.datum.beta2007-inverse", &input.to_string()))
            .unwrap()
    };
    let num = |v: &Value, path: [&str; 2]| v["result"][path[0]][path[1]].as_f64().unwrap();

    // AdV's first point, given on Gauss-Krüger zones 2 and 3: the same ground
    // point, so the same UTM answer, which is the zone-prefixed easting
    // working as intended.
    let a = fwd(serde_json::json!({"easting": "2598417.333192 m", "northing": "5930677.980308 m"}));
    let b = fwd(serde_json::json!({"easting": "3399371.190396 m", "northing": "5930724.531323 m"}));
    assert_eq!(a["ok"], true, "{a}");
    assert_eq!(b["ok"], true, "{b}");
    for f in ["easting", "northing"] {
        assert!(
            (num(&a, [f, "value"]) - num(&b, [f, "value"])).abs() < 1e-5,
            "zones 2 and 3 disagree on {f}: {a} {b}"
        );
    }
    assert_eq!(a["result"]["zone"], 32, "{a}");

    for (gk, east, north) in [
        (4u8, 4_599_289.0_f64, 5_820_787.0_f64),
        (3u8, 3_392_332.0, 5_644_501.0),
        (2u8, 2_567_468.0, 5_644_890.0),
        (4u8, 4_468_390.0, 5_333_776.0),
        (4u8, 4_641_000.0, 6_002_000.0),
    ] {
        let f = fwd(serde_json::json!({
            "easting": format!("{east} m"), "northing": format!("{north} m"),
        }));
        assert_eq!(f["ok"], true, "zone {gk}: {f}");
        let zone = f["result"]["zone"].as_u64().unwrap();
        assert!((32..=33).contains(&zone), "UTM zone {zone} in Germany: {f}");
        // The datum move between DHDN90 and ETRS89 is metres across Germany,
        // never zero and never the hundreds of metres a wrong ellipsoid gives.
        let shift = num(&f, ["shift", "value"]);
        assert!(
            (10.0..1000.0).contains(&shift),
            "{shift} m at {east}, {north}"
        );
        // UTM's scale stays near 0.9996 and grid north leans under 3° from
        // true north anywhere in Germany. A convergence in radians or in the
        // wrong units would be far outside this.
        let k = f["result"]["scale_factor"].as_f64().unwrap();
        assert!(
            (0.9996..1.0006).contains(&k),
            "scale {k} at {east}, {north}"
        );
        assert!(num(&f, ["convergence", "value"]).abs() < 3.0, "{f}");

        // And back onto the same Gauss-Krüger zone, to a tenth of a millimetre.
        let r = inv(serde_json::json!({
            "easting": format!("{} m", num(&f, ["easting", "value"])),
            "northing": format!("{} m", num(&f, ["northing", "value"])),
            "utm_zone": zone,
            "gk_zone": gk,
        }));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["result"]["zone"], gk, "{r}");
        assert!((num(&r, ["easting", "value"]) - east).abs() < 1e-4, "{r}");
        assert!((num(&r, ["northing", "value"]) - north).abs() < 1e-4, "{r}");
        // Both directions report the same datum shift at the same point.
        assert!((num(&r, ["shift", "value"]) - shift).abs() < 1e-3, "{r}");
    }

    // A forced zone says so, and still answers.
    let f = fwd(serde_json::json!({
        "easting": "3399371.190396 m", "northing": "5930724.531323 m", "utm_zone": 33,
    }));
    assert_eq!(f["ok"], true, "{f}");
    assert_eq!(f["result"]["zone"], 33, "{f}");
    assert!(
        f["meta"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "NONSTANDARD_ZONE"),
        "{f}"
    );

    // An easting with no zone in front of it is refused, and so is a point
    // off the grid.
    let f = fwd(serde_json::json!({"easting": "399340.602 m", "northing": "5928794.178 m"}));
    assert_eq!(f["error"]["code"], "INVALID_INPUT", "{f}");
    let f = fwd(serde_json::json!({"easting": "2300000 m", "northing": "5100000 m"}));
    assert_eq!(f["error"]["code"], "OUT_OF_DOMAIN", "{f}");
    let r = inv(serde_json::json!({
        "easting": "500000 m", "northing": "4000000 m", "utm_zone": 32,
    }));
    assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{r}");
}

#[test]
fn ch1903plus_moves_switzerland_south_west_and_up_and_round_trips() {
    // add-international-grids, geodesy/national-grids: the CH1903+ to ETRS89
    // datum step by swisstopo's three parameters.
    let call = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.datum.ch1903plus", &input.to_string()))
            .unwrap()
    };
    let num = |v: &Value, path: [&str; 2]| v["result"][path[0]][path[1]].as_f64().unwrap();
    for (lat, lon, h) in [
        (46.947975_f64, 7.447447_f64, 590.0_f64),
        (47.370080, 8.544200, 455.0),
        (46.207400, 6.155800, 420.0),
        (46.497800, 9.838300, 1870.0),
        (46.004400, 8.951600, 320.0),
    ] {
        let f = call(serde_json::json!({
            "lat": lat, "lon": lon, "height": format!("{h} m"),
        }));
        assert_eq!(f["ok"], true, "{f}");
        let (a, b) = (num(&f, ["lat", "value"]), num(&f, ["lon", "value"]));
        // The translation carries a Swiss position south, west and up: about
        // 145 m of latitude, 70 m of longitude, and 50 m of height.
        assert!(a < lat && b < lon, "south and west: {f}");
        let shift = num(&f, ["shift", "value"]);
        assert!((140.0..190.0).contains(&shift), "{shift} m at {lat}, {lon}");
        let up = num(&f, ["height_change", "value"]);
        assert!(
            (45.0..55.0).contains(&up),
            "{up} m of height at {lat}, {lon}"
        );
        // The azimuth is into the third quadrant, south-west.
        let az = num(&f, ["azimuth", "value"]);
        assert!((180.0..270.0).contains(&az), "azimuth {az} at {lat}, {lon}");
        // The reported shift is the horizontal move the answer implies.
        assert!(
            (num(&f, ["height", "value"]) - (h + up)).abs() < 1e-9,
            "the height change is the difference: {f}"
        );

        // And back, to a nanodegree and a tenth of a millimetre.
        let r = call(serde_json::json!({
            "lat": a, "lon": b, "height": format!("{} m", num(&f, ["height", "value"])),
            "direction": "to-ch1903-plus",
        }));
        assert_eq!(r["ok"], true, "{r}");
        assert!((num(&r, ["lat", "value"]) - lat).abs() < 1e-11, "{r}");
        assert!((num(&r, ["lon", "value"]) - lon).abs() < 1e-11, "{r}");
        assert!((num(&r, ["height", "value"]) - h).abs() < 1e-4, "{r}");
        // Going back moves it the other way, by the same amount. The two
        // directions measure the move on different ellipsoids and from
        // different latitudes, so they agree to centimetres rather than
        // exactly.
        assert!((num(&r, ["shift", "value"]) - shift).abs() < 0.05, "{r}");
        assert!(
            (num(&r, ["height_change", "value"]) + up).abs() < 1e-6,
            "{r}"
        );

        // Every answer carries swisstopo's warning about CH1903 against
        // CH1903+, which is the 1.6 m trap this tool cannot detect for you.
        let note = f["meta"]["context"]["ch1903_note"]
            .as_str()
            .or_else(|| f["context"]["ch1903_note"].as_str())
            .unwrap_or("");
        assert!(note.contains("1.6 m"), "the CH1903 warning is missing: {f}");
    }
    // The height is part of the step: 100 m of height error moves the
    // latitude about 2 mm, which is the figure the tool's limitations give.
    let a = call(serde_json::json!({"lat": 46.95, "lon": 7.45, "height": "500 m"}));
    let b = call(serde_json::json!({"lat": 46.95, "lon": 7.45, "height": "600 m"}));
    let d = (num(&a, ["lat", "value"]) - num(&b, ["lat", "value"])).abs() * 111_320.0;
    assert!(
        (0.001..0.004).contains(&d),
        "100 m of height moved the latitude {d} m"
    );
}

#[test]
fn sageoid2010_heights_round_trip_and_stay_in_the_grids_range() {
    // add-international-grids, geodesy/national-grids: GNSS heights to the
    // South African Land Levelling Datum by CD:NGI's SAGEOID2010, read from
    // the committed package.
    gp_base::assets::put(
        "sageoid2010@2010/sageoid2010.grid",
        &std::fs::read(format!(
            "{}/../../../assets/data/sageoid2010/2010/sageoid2010.grid",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    );
    let call = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.height.sageoid2010", &input.to_string()))
            .unwrap()
    };
    let num = |v: &Value, f: &str| v["result"][f]["value"].as_f64().unwrap();
    for (lat, lon, h) in [
        (-25.74, 28.21, 1400.0),
        (-33.93, 18.43, 40.0),
        (-29.86, 31.02, 30.0),
        (-34.83, 20.01, 30.0),
        (-22.35, 30.04, 560.0),
    ] {
        let up = call(serde_json::json!({"lat": lat, "lon": lon, "height": h}));
        assert_eq!(up["ok"], true, "{up}");
        let n = num(&up, "geoid_height");
        // The grid's own nodes run from 3.81 m to 37.98 m (gdalinfo -stats on
        // za_cdngi_sageoid2010.tif), and bilinear interpolation cannot leave
        // that range.
        assert!((3.81..=37.99).contains(&n), "{lat}, {lon}: N {n}");
        assert!((num(&up, "converted") - (h - n)).abs() < 1e-9, "{up}");
        assert_eq!(num(&up, "ellipsoidal"), h, "{up}");
        let back = call(serde_json::json!({
            "lat": lat, "lon": lon, "height": num(&up, "converted"), "from": "orthometric"
        }));
        assert_eq!(back["ok"], true, "{back}");
        assert!((num(&back, "converted") - h).abs() < 1e-9, "{back}");
        assert_eq!(num(&back, "geoid_height"), n, "{back}");
    }
    // The grid's corners answer; a step past any edge does not.
    for (lat, lon) in [(-35.0, 16.0), (-22.0, 33.0)] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "height": 0}));
        assert_eq!(r["ok"], true, "{lat}, {lon}: {r}");
    }
    for (lat, lon) in [
        (-35.01, 25.0),
        (-21.99, 25.0),
        (-28.0, 15.99),
        (-28.0, 33.01),
    ] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "height": 0}));
        assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{lat}, {lon}: {r}");
    }
}

#[test]
fn raf20_heights_round_trip_and_stay_in_the_grids_range() {
    // add-international-grids, geodesy/national-grids: GNSS heights to
    // NGF-IGN69 altitudes by IGN's RAF20, read from the committed package.
    gp_base::assets::put(
        "raf20@2020/raf20.grid",
        &std::fs::read(format!(
            "{}/../../../assets/data/raf20/2020/raf20.grid",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    );
    let call = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.height.raf20", &input.to_string())).unwrap()
    };
    let num = |v: &Value, f: &str| v["result"][f]["value"].as_f64().unwrap();
    for (lat, lon, h) in [
        (48.85, 2.35, 150.0),
        (48.39, -4.49, 80.0),
        (43.28, 5.37, 200.0),
        (42.94, 0.14, 2930.0),
        (51.03, 2.38, 50.0),
    ] {
        let up = call(serde_json::json!({"lat": lat, "lon": lon, "height": h}));
        assert_eq!(up["ok"], true, "{up}");
        let n = num(&up, "geoid_height");
        // The grid's own nodes run from 42.07 m to 56.43 m (gdalinfo -stats on
        // fr_ign_RAF20.tif), and bilinear interpolation cannot leave that range.
        assert!((42.07..=56.43).contains(&n), "{lat}, {lon}: N {n}");
        assert!((num(&up, "converted") - (h - n)).abs() < 1e-9, "{up}");
        let back = call(serde_json::json!({
            "lat": lat, "lon": lon, "height": num(&up, "converted"), "from": "orthometric"
        }));
        assert!((num(&back, "converted") - h).abs() < 1e-9, "{back}");
        assert_eq!(num(&back, "geoid_height"), n, "{back}");
    }
    // The file's longitude spacing is 1/30 to thirteen digits, which puts its
    // east edge at 8.499999999986°E: exactly 8.5°E is refused, as PROJ's
    // vgridshift on the same file refuses it, and 8.49999999998°E answers.
    for (lat, lon) in [(42.0, -5.5), (51.5, 8.499_999_999_98)] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "height": 0}));
        assert_eq!(r["ok"], true, "{lat}, {lon}: {r}");
    }
    for (lat, lon) in [(41.99, 2.0), (51.51, 2.0), (46.0, -5.51), (46.0, 8.5)] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "height": 0}));
        assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{lat}, {lon}: {r}");
    }
}

#[test]
fn nzgeoid2016_heights_round_trip_and_stay_in_the_grids_range() {
    // add-international-grids, geodesy/national-grids: GNSS heights to
    // NZVD2016 heights by LINZ's NZGeoid2016, read from the committed package.
    gp_base::assets::put(
        "nzgeoid2016@2016/nzgeoid2016.grid",
        &std::fs::read(format!(
            "{}/../../../assets/data/nzgeoid2016/2016/nzgeoid2016.grid",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    );
    let call = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.height.nzgeoid2016", &input.to_string()))
            .unwrap()
    };
    let num = |v: &Value, f: &str| v["result"][f]["value"].as_f64().unwrap();
    for (lat, lon, h) in [
        (-36.85, 174.76, 60.0),
        (-41.28, 174.78, 40.0),
        (-43.60, 170.14, 3740.0),
        (-46.90, 168.13, 30.0),
        (-37.69, 178.55, 150.0),
    ] {
        let up = call(serde_json::json!({"lat": lat, "lon": lon, "height": h}));
        assert_eq!(up["ok"], true, "{up}");
        let n = num(&up, "geoid_height");
        // The grid's own nodes run from -46.63 m to 54.32 m (gdalinfo -stats
        // on nz_linz_nzgeoid2016.tif), and bilinear interpolation cannot leave
        // that range.
        assert!((-46.63..=54.32).contains(&n), "{lat}, {lon}: N {n}");
        assert!((num(&up, "converted") - (h - n)).abs() < 1e-9, "{up}");
        let back = call(serde_json::json!({
            "lat": lat, "lon": lon, "height": num(&up, "converted"), "from": "orthometric"
        }));
        assert!((num(&back, "converted") - h).abs() < 1e-9, "{back}");
        assert_eq!(num(&back, "geoid_height"), n, "{back}");
    }
    for (lat, lon) in [(-60.0, 160.0), (-25.0, 180.0)] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "height": 0}));
        assert_eq!(r["ok"], true, "{lat}, {lon}: {r}");
    }
    // 180° and -180° are one meridian: both answer, the same, as PROJ's
    // vgridshift answers both (-50.259651 m at 25°S for h = 0).
    let east = call(serde_json::json!({"lat": -25.0, "lon": 180.0, "height": 0}));
    let west = call(serde_json::json!({"lat": -25.0, "lon": -180.0, "height": 0}));
    assert_eq!(east["result"], west["result"]);
    assert!((num(&east, "converted") + 50.259651).abs() < 1e-6, "{east}");
    // Past each edge, and the Chatham Islands, east of 180°.
    for (lat, lon) in [
        (-60.01, 170.0),
        (-24.99, 170.0),
        (-40.0, 159.99),
        (-43.95, -176.56),
    ] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "height": 0}));
        assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{lat}, {lon}: {r}");
    }
}

#[test]
fn rgf93_round_trips_and_stops_at_the_grids_edge() {
    // add-international-grids, geodesy/national-grids: NTF to RGF93 by IGN's
    // gr3df97a, read from the committed packages.
    for axis in ["x", "y", "z"] {
        gp_base::assets::put(
            &format!("gr3df97a@1997/t{axis}.grid"),
            &std::fs::read(format!(
                "{}/../../../assets/data/gr3df97a/1997/t{axis}.grid",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap(),
        );
    }
    let call = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.datum.rgf93", &input.to_string())).unwrap()
    };
    let num = |r: &Value, k: &str| r["result"][k]["value"].as_f64().unwrap();
    let mut worst: f64 = 0.0;
    for lat in [41.4, 43.0, 45.0, 47.0, 49.0, 51.0] {
        for lon in [-4.5, -1.0, 2.5, 6.0, 9.4] {
            let f = call(serde_json::json!({"lat": lat, "lon": lon}));
            assert_eq!(f["ok"], true, "{f}");
            // The grid's translations, inside the range of its nodes.
            for (k, lo, hi) in [
                ("tx", -171.8, -159.5),
                ("ty", -67.2, -54.4),
                ("tz", 314.1, 323.5),
            ] {
                assert!((lo..=hi).contains(&num(&f, k)), "{k} {f}");
            }
            // NTF and RGF93 positions are tens of metres apart everywhere in
            // the grid; at 5,000 random points the move was 31.8 to 81.7 m.
            let shift = num(&f, "shift");
            assert!((30.0..85.0).contains(&shift), "{shift} m at {lat}, {lon}");
            let b = call(serde_json::json!({
                "lat": num(&f, "lat"),
                "lon": num(&f, "lon"),
                "height": num(&f, "height"),
                "direction": "to-ntf",
            }));
            let dlat = (num(&b, "lat") - lat) * 111_200.0;
            let dlon = (num(&b, "lon") - lon) * 111_200.0 * lat.to_radians().cos();
            worst = worst.max(dlat.hypot(dlon));
        }
    }
    // The forward reads the grid where IGN's mean translation lands, not at
    // the exact RGF93 point the reverse reads it at; the difference is under
    // a millimetre.
    assert!(worst < 1e-3, "round trip off by {worst} m");
    // The reverse reads the grid at the point given, so the corners answer
    // and a step past them does not.
    for (lat, lon) in [(41.0, -5.5), (52.0, 10.0), (41.0, 10.0), (52.0, -5.5)] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "direction": "to-ntf"}));
        assert_eq!(r["ok"], true, "{r}");
    }
    for (lat, lon) in [(40.99, 3.0), (52.01, 3.0), (46.0, -5.51), (46.0, 10.01)] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "direction": "to-ntf"}));
        assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{r}");
    }
    // Without a height the NTF height is taken as 0, the same as giving it.
    let a = call(serde_json::json!({"lat": 46.0, "lon": 2.0}));
    let b = call(serde_json::json!({"lat": 46.0, "lon": 2.0, "height": 0}));
    assert_eq!(a["result"], b["result"]);
}

#[test]
fn nad83csrs_epochs_round_trip_scale_with_time_and_stop_at_the_grid() {
    // add-international-grids, geodesy/national-grids: NAD83(CSRS) between
    // epochs by NRCan's velocity grid v7, read from the committed packages.
    for c in ["e", "n", "u"] {
        gp_base::assets::put(
            &format!("nad83v70vg@7.0/v{c}.grid"),
            &std::fs::read(format!(
                "{}/../../../assets/data/nad83v70vg/7.0/v{c}.grid",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap(),
        );
    }
    let call = |lat: f64, lon: f64, h: f64, t1: f64, t2: f64| -> Value {
        let input = serde_json::json!({
            "lat": lat, "lon": lon, "height": format!("{h} m"), "from_epoch": t1, "to_epoch": t2,
        });
        serde_json::from_str(&REGISTRY.invoke("geodesy.datum.nad83csrs-epoch", &input.to_string()))
            .unwrap()
    };
    let num = |r: &Value, k: &str| -> f64 {
        r["result"][k]["value"]
            .as_f64()
            .or_else(|| r["result"][k].as_f64())
            .unwrap()
    };
    for (lat, lon, h) in [
        (45.42, -75.70, 80.0),
        (49.90, -97.14, 210.0),
        (58.77, -94.17, 20.0),
        (51.04, -114.07, 1030.0),
        (49.28, -123.12, 20.0),
        (74.70, -94.83, 40.0),
    ] {
        let f = call(lat, lon, h, 1997.0, 2010.0);
        assert_eq!(f["ok"], true, "{f}");
        // Twice the years, twice the move: the velocities are read at the
        // starting point, so the motion is linear in time (to a part in a
        // million, as the ground distance is measured along the move).
        let f2 = call(lat, lon, h, 1997.0, 2023.0);
        assert!(
            (num(&f2, "shift") - 2.0 * num(&f, "shift")).abs() < 1e-6 * num(&f, "shift"),
            "{f2}"
        );
        assert!((num(&f2, "height_change") - 2.0 * num(&f, "height_change")).abs() < 1e-9);
        // The move is the velocities times 13 years: the grid's horizontal
        // speed, at most about 44 mm a year anywhere in it. The velocities
        // apply at the point's height and the shift is measured on the
        // ellipsoid, so the two differ by the factor h / R, under 0.02%.
        let speed = num(&f, "v_north").hypot(num(&f, "v_east"));
        let moved = speed * 13.0 / 1000.0;
        assert!(
            (num(&f, "shift") - moved).abs() <= moved * (h / 6.3e6 + 1e-9),
            "{f}"
        );
        assert!((num(&f, "height_change") - num(&f, "v_up") * 13.0 / 1000.0).abs() < 1e-9);
        assert!(speed < 45.0 && num(&f, "v_up").abs() < 30.0, "{f}");
        // Back to 1997.0 from the 2010.0 position: the grid is read a few
        // millimetres away, so the start returns to well under a millimetre.
        let b = call(
            num(&f, "lat"),
            num(&f, "lon"),
            num(&f, "height"),
            2010.0,
            1997.0,
        );
        assert!(((num(&b, "lat") - lat) * 111_200.0).abs() < 1e-6, "{b}");
        assert!(((num(&b, "lon") - lon) * 111_200.0).abs() < 1e-6, "{b}");
        assert!((num(&b, "height") - h).abs() < 1e-6, "{b}");
    }
    // Around Hudson Bay the ground rises: Churchill about 9 mm a year.
    let c = call(58.77, -94.17, 20.0, 1997.0, 2010.0);
    assert!((8.0..10.5).contains(&num(&c, "v_up")), "{c}");
    // The grid's edges: 41°N to 85°N, 142°W to 40°W.
    for (lat, lon) in [(41.0, -142.0), (85.0, -40.0)] {
        assert_eq!(call(lat, lon, 0.0, 1997.0, 2010.0)["ok"], true);
    }
    for (lat, lon) in [
        (40.99, -80.0),
        (85.01, -80.0),
        (60.0, -142.01),
        (60.0, -39.99),
    ] {
        let r = call(lat, lon, 0.0, 1997.0, 2010.0);
        assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{r}");
    }
}

/// Puts every committed tile of a tiled height grid, and checks the tool's
/// own tile list is exactly the tiles committed and pinned in the registry.
fn put_tiles(id: &str, version: &str, names: &[&str]) {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let dir = format!("{root}/assets/data/{id}/{version}");
    let mut committed: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    committed.sort();
    let mut listed: Vec<String> = names.iter().map(|n| format!("{n}.grid")).collect();
    listed.sort();
    assert_eq!(
        committed, listed,
        "{id}: the tool's tiles and the committed ones"
    );
    let registry: Value = serde_json::from_str(
        &std::fs::read_to_string(format!("{root}/assets/registry.json")).unwrap(),
    )
    .unwrap();
    let entry = registry["assets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == id && a["version"] == version)
        .unwrap();
    let mut pinned: Vec<String> = entry["files"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    pinned.sort();
    assert_eq!(pinned, listed, "{id}: the registry's tiles");
    for name in &committed {
        let bytes = std::fs::read(format!("{dir}/{name}")).unwrap();
        // Far under Cloudflare's 25 MiB cap on one served file.
        assert!(bytes.len() < 2_000_000, "{name}: {} bytes", bytes.len());
        gp_base::assets::put(&format!("{id}@{version}/{name}"), &bytes);
    }
}

/// Where tiles meet, every tile holding the point reads the same value: the
/// tiles overlap and share their nodes.
fn tiles_agree_on_their_edges(id: &str, version: &str, degrees: f64, names: &[&str]) {
    let dir = format!(
        "{}/../../../assets/data/{id}/{version}",
        env!("CARGO_MANIFEST_DIR")
    );
    let corner = |name: &str| {
        let s: f64 = name[1..3].parse().unwrap();
        let w: f64 = name[4..7].parse().unwrap();
        (
            if name.starts_with('s') { -s } else { s },
            if &name[3..4] == "w" { -w } else { w },
        )
    };
    let files: Vec<(f64, f64, Vec<u8>)> = names
        .iter()
        .map(|n| {
            let (s, w) = corner(n);
            (s, w, std::fs::read(format!("{dir}/{n}.grid")).unwrap())
        })
        .collect();
    let mut compared = 0;
    for (s, w, _) in &files {
        // Points along the tile's south and west edges, and its corner.
        for k in 0..=8 {
            let t = f64::from(k) / 8.0 * degrees;
            for (lat, lon) in [(*s, w + t), (s + t, *w)] {
                let values: Vec<f64> = files
                    .iter()
                    .filter(|(ts, tw, _)| {
                        (*ts..=ts + degrees).contains(&lat) && (*tw..=tw + degrees).contains(&lon)
                    })
                    .filter_map(|(_, _, b)| gp_geo::vgrid::Grid::parse(b).unwrap().at(lat, lon))
                    .collect();
                for v in &values[1.min(values.len())..] {
                    assert!(
                        (v - values[0]).abs() < 1e-9,
                        "{id} at {lat}, {lon}: {values:?}"
                    );
                    compared += 1;
                }
            }
        }
    }
    assert!(compared > 20, "{id}: only {compared} edge points compared");
}

#[test]
fn cgg2013a_heights_round_trip_and_its_tiles_agree() {
    // add-international-grids, geodesy/national-grids: GNSS heights to
    // CGVD2013 heights by NRCan's CGG2013a, read from the committed tiles.
    put_tiles("cgg2013a", "2013a", gp_grids::cgg::TILES.names);
    tiles_agree_on_their_edges("cgg2013a", "2013a", 20.0, gp_grids::cgg::TILES.names);
    let call = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.height.cgg2013a", &input.to_string()))
            .unwrap()
    };
    let num = |v: &Value, f: &str| v["result"][f]["value"].as_f64().unwrap();
    for (lat, lon, h) in [
        (45.42, -75.70, 100.0),
        (49.28, -123.12, 20.0),
        (60.57, -140.41, 5959.0),
        (82.50, -62.35, 50.0),
        (47.57, -52.68, 150.0),
        (60.0, -100.0, 300.0),
    ] {
        let up = call(serde_json::json!({"lat": lat, "lon": lon, "height": h}));
        assert_eq!(up["ok"], true, "{up}");
        let n = num(&up, "geoid_height");
        // The grid's nodes run from -69.013 m to 68.611 m over its whole
        // extent (every node read from ca_nrc_CGG2013an83.tif), and bilinear
        // interpolation cannot leave that range.
        assert!((-69.013..=68.611).contains(&n), "{lat}, {lon}: N {n}");
        assert!((num(&up, "converted") - (h - n)).abs() < 1e-9, "{up}");
        let back = call(serde_json::json!({
            "lat": lat, "lon": lon, "height": num(&up, "converted"), "from": "orthometric"
        }));
        assert!((num(&back, "converted") - h).abs() < 1e-9, "{back}");
        assert_eq!(num(&back, "geoid_height"), n, "{back}");
    }
    // The served tiles' own corners answer; just past them nothing does.
    for (lat, lon) in [(20.0, -160.0), (89.98, -40.02), (20.0, -40.02)] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "height": 0}));
        assert_eq!(r["ok"], true, "{lat}, {lon}: {r}");
    }
    for (lat, lon) in [
        (19.99, -100.0),
        (50.0, -160.01),
        (50.0, -39.99),
        (89.99, -100.0),
    ] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "height": 0}));
        assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{lat}, {lon}: {r}");
    }
}

#[test]
fn ausgeoid2020_heights_round_trip_and_its_tiles_agree() {
    // add-international-grids, geodesy/national-grids: GNSS heights to AHD
    // heights by GA's AUSGeoid2020, read from the committed tiles.
    put_tiles("ausgeoid2020", "20180201", gp_grids::ausgeoid::TILES.names);
    tiles_agree_on_their_edges(
        "ausgeoid2020",
        "20180201",
        10.0,
        gp_grids::ausgeoid::TILES.names,
    );
    let call = |input: serde_json::Value| -> Value {
        serde_json::from_str(&REGISTRY.invoke("geodesy.height.ausgeoid2020", &input.to_string()))
            .unwrap()
    };
    let num = |v: &Value, f: &str| v["result"][f]["value"].as_f64().unwrap();
    for (lat, lon, h) in [
        (-35.31, 149.12, 600.0),
        (-12.46, 130.85, 30.0),
        (-31.95, 115.86, 10.0),
        (-42.88, 147.33, 20.0),
        (-10.42, 105.68, 20.0),
        (-30.0, 140.0, 100.0),
        (-24.74, 153.74, 0.0),
    ] {
        let up = call(serde_json::json!({"lat": lat, "lon": lon, "height": h}));
        assert_eq!(up["ok"], true, "{up}");
        let n = num(&up, "geoid_height");
        // The grid's values run from -41.417 m to 75.140 m (every node with
        // a value in au_ga_AUSGeoid2020_20180201.tif), and a weighted mean
        // of nodes, reweighted or not, cannot leave that range.
        assert!((-41.417..=75.140).contains(&n), "{lat}, {lon}: N {n}");
        assert!((num(&up, "converted") - (h - n)).abs() < 1e-9, "{up}");
        let back = call(serde_json::json!({
            "lat": lat, "lon": lon, "height": num(&up, "converted"), "from": "orthometric"
        }));
        assert!((num(&back, "converted") - h).abs() < 1e-9, "{back}");
        assert_eq!(num(&back, "geoid_height"), n, "{back}");
    }
    // Offshore, past the grid's edges, and in a square with no tile.
    for (lat, lon) in [
        (-30.0, 160.0),
        (-40.0, 155.0),
        (-7.9, 140.0),
        (-61.0, 140.0),
        (-30.0, 92.9),
        (-30.0, 174.1),
        (-45.0, 170.0),
    ] {
        let r = call(serde_json::json!({"lat": lat, "lon": lon, "height": 0}));
        assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{lat}, {lon}: {r}");
    }
}
