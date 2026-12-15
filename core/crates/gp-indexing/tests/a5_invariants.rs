//! The A5 tools: what each must do, as their derivation notes state, over
//! points spread across the globe and every resolution.

use gp_indexing::REGISTRY;
use serde_json::{Value, json};

fn call(id: &str, input: Value) -> Value {
    let r: Value = serde_json::from_str(&REGISTRY.invoke(id, &input.to_string())).unwrap();
    assert_eq!(r["ok"], true, "{id} {input}: {r}");
    r["result"].clone()
}

fn num(r: &Value, k: &str) -> f64 {
    r[k]["value"].as_f64().or(r[k].as_f64()).unwrap()
}

fn points() -> Vec<(f64, f64, u32)> {
    let mut out = vec![
        (51.5074, -0.1276, 10),
        (89.999, 0.0, 5),
        (-89.999, 120.0, 12),
    ];
    let mut s: u32 = 0x5eed_a5a5;
    let mut next = || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(s) / 4_294_967_296.0
    };
    for i in 0..60 {
        out.push((-89.0 + 178.0 * next(), -180.0 + 360.0 * next(), i % 30));
    }
    out
}

#[test]
fn a5_invariants() {
    let mut area_at = std::collections::HashMap::new();
    for (lat, lon, res) in points() {
        let p = call(
            "indexing.a5.lon-lat-to-cell",
            json!({"lat": lat, "lon": lon, "resolution": res}),
        );
        let cell = p["cell"].as_str().unwrap().to_owned();

        // The center indexes back to the same cell.
        let back = call(
            "indexing.a5.lon-lat-to-cell",
            json!({"lat": num(&p, "center_lat"), "lon": num(&p, "center_lon"), "resolution": res}),
        );
        assert_eq!(back["cell"], p["cell"], "{lat},{lon} r{res}");

        // The boundary tool reads the same cell: same center and area, a
        // closed ring, and the resolution the index carries.
        let b = call("indexing.a5.cell-boundary", json!({"cell": cell}));
        assert_eq!(b["cell"], p["cell"]);
        assert_eq!(num(&b, "lat"), num(&p, "center_lat"));
        assert_eq!(num(&b, "area"), num(&p, "area"));
        let ring = b["boundary"].as_array().unwrap();
        assert!(ring.len() >= 6);
        assert_eq!(ring[0], ring[ring.len() - 1]);
        let r = num(&b, "resolution") as u32;
        assert!(r == res || (res == 30 && r == 29), "{r} for {res}");

        // Every cell at one resolution has the same area, a quarter of the
        // one above it from resolution 2 on.
        let a = num(&b, "area");
        assert!(a > 0.0);
        if let Some(prev) = area_at.insert(r, a) {
            assert_eq!(prev, a, "resolution {r}");
        }

        // Every child's parent is the cell, one resolution finer.
        if r < 30 {
            let h = call("indexing.a5.hierarchy", json!({"cell": cell}));
            assert_eq!(num(&h, "resolution") as u32, r);
            let kids = h["children"].as_array().unwrap();
            assert_eq!(kids.len(), if r == 0 { 5 } else { 4 });
            for k in kids {
                let kb = call("indexing.a5.cell-boundary", json!({"cell": k["cell"]}));
                assert_eq!(num(&kb, "resolution") as u32, r + 1);
                // A resolution 30 child has no hierarchy of its own to ask.
                if r < 29 {
                    let kh = call("indexing.a5.hierarchy", json!({"cell": k["cell"]}));
                    assert_eq!(kh["parent"], p["cell"]);
                }
            }
        }
    }
    for r in 2..30 {
        if let (Some(a), Some(b)) = (area_at.get(&r), area_at.get(&(r + 1))) {
            assert!((a / b - 4.0).abs() < 1e-9, "r{r}: {a} / {b}");
        }
    }
}
