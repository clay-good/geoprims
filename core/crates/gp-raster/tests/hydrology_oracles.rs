//! Hydrology against WhiteboxTools 2.4.0 and RichDEM 2.3.1 (add-raster-hydrology
//! tasks 3 to 6): filling here, then D8 directions, accumulation and streams. Seeded terrains with planted and nested pits, a third of them with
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

/// The D8 neighbours as (row step, column step, WhiteboxTools code).
const WBT: [(i64, i64, i64); 8] = [
    (0, 1, 2),
    (1, 1, 4),
    (1, 0, 8),
    (1, -1, 16),
    (0, -1, 32),
    (-1, -1, 64),
    (-1, 0, 128),
    (-1, 1, 1),
];

fn windows(name: &str) -> Value {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("JSON")
}

fn input_of(c: &Value, no_data: f64, extra: Value) -> String {
    let rows: Vec<Value> = c["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| json!({ "row": r }))
        .collect();
    let mut input = json!({
        "elevations": rows,
        "cell_size": format!("{} m", c["cell_size"].as_f64().unwrap()),
        "no_data": no_data,
    });
    for (k, v) in extra.as_object().unwrap() {
        input[k] = v.clone();
    }
    input.to_string()
}

/// The drop per unit distance from cell i to its neighbour along `code`, if
/// that neighbour holds data.
fn slope_to(z: &[Option<f64>], w: usize, i: usize, code: i64, cell: f64) -> Option<f64> {
    let h = z.len() / w;
    let (dr, dc, _) = WBT.iter().find(|d| d.2 == code)?;
    let (r, c) = ((i / w) as i64 + dr, (i % w) as i64 + dc);
    if r < 0 || c < 0 || r >= h as i64 || c >= w as i64 {
        return None;
    }
    let zn = z[r as usize * w + c as usize]?;
    let dist = if dr.abs() + dc.abs() == 2 {
        cell * std::f64::consts::SQRT_2
    } else {
        cell
    };
    Some((z[i]? - zn) / dist)
}

#[test]
fn d8_matches_whitebox_except_ties() {
    let fx = windows("hydrology_d8_whitebox.json");
    let no_data = fx["no_data"].as_f64().unwrap();
    let cases = fx["d8"].as_array().unwrap();
    assert!(cases.len() >= 1_000);
    let (mut cells, mut ties) = (0usize, 0usize);
    for (k, c) in cases.iter().enumerate() {
        let out: Value = serde_json::from_str(&REGISTRY.invoke(
            "raster.hydrology.flow-direction",
            &input_of(c, no_data, json!({"method": "d8", "encoding": "whitebox"})),
        ))
        .unwrap();
        assert_eq!(out["ok"], true, "window {k}: {out}");
        let z = parse(&c["rows"], no_data);
        let w = c["rows"][0].as_str().unwrap().split(',').count();
        let ours = parse(&out["result"]["directions"], no_data);
        let theirs = c["whitebox"].as_array().unwrap();
        let cell = c["cell_size"].as_f64().unwrap();
        for (i, (x, y)) in ours.iter().zip(theirs).enumerate() {
            let at = format!("window {k}, cell {i}: geoprims {x:?}, WhiteboxTools {y}");
            match (z[i], x, y.as_i64()) {
                (None, None, None) => {}
                (Some(_), Some(x), Some(y)) => {
                    cells += 1;
                    let x = *x as i64;
                    if x == y {
                        continue;
                    }
                    // A tie: two neighbours fall equally steeply. This tool
                    // keeps the first in ESRI's order, which starts east;
                    // WhiteboxTools keeps the first in its own, which starts
                    // north-east. Either is a steepest descent, so the two
                    // may differ only where the slopes are exactly equal.
                    let s_ours = slope_to(&z, w, i, x, cell);
                    let s_theirs = slope_to(&z, w, i, y, cell);
                    assert!(s_ours.is_some() && s_ours == s_theirs, "{at}: not a tie");
                    ties += 1;
                }
                _ => panic!("no-data differs, {at}"),
            }
        }
    }
    assert!(cells > 40_000, "only {cells} cells compared");
    // Ties are the exception the task allows, not the rule.
    assert!(ties * 100 < cells, "{ties} ties in {cells} cells");
}

#[test]
fn d8_accumulation_matches_whitebox() {
    let fx = windows("hydrology_d8_whitebox.json");
    let no_data = fx["no_data"].as_f64().unwrap();
    let cases = fx["accumulation"].as_array().unwrap();
    assert!(cases.len() >= 100);
    let mut cells = 0usize;
    for (k, c) in cases.iter().enumerate() {
        let out: Value = serde_json::from_str(&REGISTRY.invoke(
            "raster.hydrology.flow-accumulation",
            &input_of(c, no_data, json!({"method": "d8"})),
        ))
        .unwrap();
        assert_eq!(out["ok"], true, "window {k}: {out}");
        let ours = parse(&out["result"]["accumulation"], no_data);
        let theirs = c["whitebox"].as_array().unwrap();
        for (i, (x, y)) in ours.iter().zip(theirs).enumerate() {
            assert_eq!(*x, y.as_f64(), "window {k}, cell {i}");
            cells += usize::from(x.is_some());
        }
    }
    assert!(cells > 15_000, "only {cells} cells compared");
}

/// Whether no neighbour of cell i inside the window is lower: water leaves the
/// window there, or would pool if it were inside.
fn is_outlet(z: &[f64], w: usize, i: usize) -> bool {
    let h = z.len() / w;
    let (r, c) = ((i / w) as i64, (i % w) as i64);
    !(-1..=1).any(|dr| {
        (-1..=1).any(|dc| {
            let (rr, cc) = (r + dr, c + dc);
            (dr, dc) != (0, 0)
                && rr >= 0
                && cc >= 0
                && rr < h as i64
                && cc < w as i64
                && z[rr as usize * w + cc as usize] < z[i]
        })
    })
}

/// Streams on a real DEM: a 150 by 150 crop of Copernicus GLO-30, conditioned
/// by the Python Priority-Flood, at four thresholds. WhiteboxTools is handed
/// the D8 pointer this tool's rule chooses, so what is compared is the stream
/// rules alone: which cells are channel, their Strahler order, and how the
/// network splits into links.
#[test]
fn streams_match_whitebox_on_glo30() {
    let fx = windows("hydrology_streams_glo30.json");
    let cell = fx["cell_size"].as_f64().unwrap();
    let rows: Vec<Value> = fx["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| json!({ "row": r }))
        .collect();
    let w = fx["rows"][0].as_str().unwrap().split(',').count();
    let z: Vec<f64> = parse(&fx["rows"], f64::NAN)
        .into_iter()
        .map(|v| v.unwrap())
        .collect();
    let networks = fx["networks"].as_array().unwrap();
    assert_eq!(networks.len(), 4);
    let mut highest = 0u64;
    for net in networks {
        let t = net["threshold_cells"].as_u64().unwrap();
        let input = json!({
            "elevations": rows,
            "cell_size": format!("{cell} m"),
            "threshold_cells": t,
        })
        .to_string();
        let out: Value =
            serde_json::from_str(&REGISTRY.invoke("raster.hydrology.streams", &input)).unwrap();
        assert_eq!(out["ok"], true, "threshold {t}: {out}");
        let r = &out["result"];
        // Each cell's order is the highest of the links through it: a
        // junction ends the links above it and starts the one below, whose
        // order is never lower.
        let theirs: Vec<u64> = net["order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o.as_u64().unwrap())
            .collect();
        let their_link: Vec<u64> = net["link"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o.as_u64().unwrap())
            .collect();
        let mut ours = vec![0u64; theirs.len()];
        let links = r["links"].as_array().unwrap();
        for v in r["vertices"].as_array().unwrap() {
            let col = (v["east"]["value"].as_f64().unwrap() / cell - 0.5).round() as usize;
            let row = (v["south"]["value"].as_f64().unwrap() / cell - 0.5).round() as usize;
            let link = v["link"].as_u64().unwrap() as usize;
            let i = row * w + col;
            ours[i] = ours[i].max(links[link - 1]["order"].as_u64().unwrap());
        }
        // WhiteboxTools' StrahlerStreamOrder adds one to a channel cell with
        // no lower neighbour each time a walk from a source reaches it
        // (`output.increment` in strahler_order.rs, for "no downslope
        // neighbour, e.g. at the edge of the grid"), so a lone first-order
        // channel ends as second order there. Those outlet cells are the
        // only place it may differ, and only by reading higher.
        for (i, (x, y)) in ours.iter().zip(&theirs).enumerate() {
            let at = format!(
                "threshold {t}, row {}, column {}: geoprims {x}, WhiteboxTools {y}",
                i / w + 1,
                i % w + 1
            );
            if *x > 0 && is_outlet(&z, w, i) {
                assert!(y >= x, "{at}");
            } else {
                assert_eq!(x, y, "{at}");
            }
        }
        assert_eq!(
            r["channel_cells"].as_u64().unwrap(),
            theirs.iter().filter(|o| **o != 0).count() as u64,
            "threshold {t}: channel cells"
        );
        // Links: the same number in all, and the same number of each order.
        // A link's order is that of its cells away from an outlet; a link
        // that is only an outlet cell (a junction where water leaves the
        // window) has no such cell in WhiteboxTools' grid, so those are
        // counted apart and must be as many in both.
        let mut their_links: std::collections::BTreeMap<u64, (Option<u64>, bool)> =
            std::collections::BTreeMap::new();
        for (i, l) in their_link.iter().enumerate().filter(|(_, l)| **l > 0) {
            let e = their_links.entry(*l).or_insert((None, true));
            if !is_outlet(&z, w, i) {
                assert!(
                    e.0.is_none_or(|o| o == theirs[i]),
                    "threshold {t}: WhiteboxTools link {l} has two orders"
                );
                e.0 = Some(theirs[i]);
                e.1 = false;
            }
        }
        assert_eq!(links.len(), their_links.len(), "threshold {t}: links found");
        let mut by_order_theirs: std::collections::BTreeMap<u64, usize> = Default::default();
        let mut outlet_links_theirs = 0;
        for (order, only_outlet) in their_links.values() {
            match order {
                Some(o) if !only_outlet => *by_order_theirs.entry(*o).or_default() += 1,
                _ => outlet_links_theirs += 1,
            }
        }
        let mut by_order_ours: std::collections::BTreeMap<u64, usize> = Default::default();
        let mut outlet_links_ours = 0;
        for l in links {
            let only_outlet = l["cells"].as_u64() == Some(1) && {
                let v = r["vertices"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|v| v["link"] == l["link"])
                    .unwrap();
                let col = (v["east"]["value"].as_f64().unwrap() / cell - 0.5).round() as usize;
                let row = (v["south"]["value"].as_f64().unwrap() / cell - 0.5).round() as usize;
                is_outlet(&z, w, row * w + col)
            };
            if only_outlet {
                outlet_links_ours += 1;
            } else {
                *by_order_ours
                    .entry(l["order"].as_u64().unwrap())
                    .or_default() += 1;
            }
        }
        assert_eq!(
            by_order_ours, by_order_theirs,
            "threshold {t}: links per order"
        );
        assert_eq!(
            outlet_links_ours, outlet_links_theirs,
            "threshold {t}: links that are only an outlet cell"
        );
        highest = highest.max(r["highest_order"].as_u64().unwrap());
    }
    // A network of a few orders, or the comparison proves little.
    assert!(highest >= 4, "highest order only {highest}");
}
