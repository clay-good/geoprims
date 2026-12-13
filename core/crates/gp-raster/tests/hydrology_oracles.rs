//! Hydrology against WhiteboxTools 2.4.0 and RichDEM 2.3.1 (add-raster-hydrology
//! task 3). Seeded terrains with planted and nested pits, a third of them with
//! a no-data hole, flat-filled by both references
//! (tools/vectors/gen_hydrology_oracles.py).
//!
//! At an epsilon of zero a fill has one right answer: every cell rises to the
//! lowest level water could leave it by. So where the three agree on where
//! water can leave, they must agree exactly, cell for cell, with the same fill
//! volume. Two differences of convention are handled in the generator and
//! here, each written down where it applies.

use gp_raster::REGISTRY;
use serde_json::{Value, json};

fn parse(rows: &Value, no_data: f64) -> Vec<Option<f64>> {
    rows.as_array()
        .unwrap()
        .iter()
        .flat_map(|r| {
            // The fixture holds bare strings; the tool returns {"row": "..."}.
            r.as_str()
                .or_else(|| r["row"].as_str())
                .unwrap()
                .split(',')
                .map(|x| {
                    let v: f64 = x.trim().parse().unwrap();
                    (v != no_data && !v.is_nan()).then_some(v)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The input with an oracle's moved cells applied.
fn apply(before: &[Option<f64>], moved: &Value, no_data: f64) -> Vec<Option<f64>> {
    let mut out = before.to_vec();
    for m in moved.as_array().unwrap() {
        let v = m[1].as_f64().unwrap();
        out[m[0].as_u64().unwrap() as usize] = (v != no_data).then_some(v);
    }
    out
}

fn volume(before: &[Option<f64>], after: &[Option<f64>], area: f64) -> f64 {
    before
        .iter()
        .zip(after)
        .filter_map(|(b, a)| Some((a.as_ref()? - b.as_ref()?) * area))
        .sum()
}

#[test]
fn flat_fill_matches_whitebox_and_richdem() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/hydrology_oracles.json"
    );
    let fx: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("JSON");
    let no_data = fx["no_data"].as_f64().unwrap();
    let cases = fx["cases"].as_array().unwrap();
    assert!(cases.len() >= 20);
    let (mut moved, mut exact, mut richdem) = (0usize, 0usize, 0usize);
    for (k, c) in cases.iter().enumerate() {
        let cell = c["cell_size"].as_f64().unwrap();
        let rows: Vec<Value> = c["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| json!({ "row": r }))
            .collect();
        let input = json!({
            "elevations": rows,
            "cell_size": format!("{cell} m"),
            "method": "fill",
            "epsilon": 0,
            "no_data": no_data,
        })
        .to_string();
        let out: Value =
            serde_json::from_str(&REGISTRY.invoke("raster.hydrology.fill", &input)).unwrap();
        assert_eq!(out["ok"], true, "case {k}: {out}");
        let before = parse(&c["rows"], no_data);
        let ours = parse(&out["result"]["conditioned"], no_data);
        let ours_v = out["result"]["fill_volume"]["value"].as_f64().unwrap();
        let hole = c["hole"].as_bool().unwrap();
        for oracle in ["whitebox", "richdem"] {
            // RichDEM fills interior no-data holes, so the generator leaves it
            // out of the cases that have one.
            if c[oracle].is_null() {
                continue;
            }
            let theirs = apply(&before, &c[oracle], no_data);
            assert_eq!(ours.len(), theirs.len(), "case {k} {oracle}: cell count");
            for (i, (x, y)) in ours.iter().zip(&theirs).enumerate() {
                let at = format!("case {k}, cell {i}: geoprims {x:?}, {oracle} {y:?}");
                assert_eq!(x.is_none(), y.is_none(), "no-data moved, {at}");
                if hole {
                    // WhiteboxTools does not let water leave beside a no-data
                    // cell, only over a lower cell holding data, so a pit that
                    // spills into the hole fills higher there than here. Here
                    // its fill may only be the same or higher, never lower.
                    if let (Some(x), Some(y)) = (x, y) {
                        assert!(x <= y, "{at}");
                    }
                } else {
                    assert_eq!(x, y, "{at}");
                }
            }
            if !hole {
                let theirs_v = volume(&before, &theirs, cell * cell);
                assert!(
                    (ours_v - theirs_v).abs() <= 1e-6,
                    "case {k}: fill volume {ours_v} m³, {oracle} {theirs_v} m³"
                );
                exact += 1;
            }
            if oracle == "richdem" {
                richdem += 1;
            }
        }
        moved += out["result"]["changed_cells"].as_u64().unwrap() as usize;
    }
    // The terrains must actually hold depressions, or agreement proves nothing.
    assert!(
        moved > 200,
        "only {moved} cells were filled across the cases"
    );
    assert!(richdem >= 12, "RichDEM checked only {richdem} cases");
    assert!(exact >= 24, "only {exact} exact comparisons");
}
