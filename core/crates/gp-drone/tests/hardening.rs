//! Hardening regressions for drone tools (2026-12-14): elevation ranges and
//! edge cases found by review.

use gp_drone::REGISTRY;
use serde_json::{Value, json};

fn call(id: &str, input: &Value) -> Value {
    serde_json::from_str(&REGISTRY.invoke(id, &input.to_string())).expect("envelope is JSON")
}

fn follow(extra: Value) -> Value {
    let mut input = json!({
        "waypoints": [
            {"lat":39.74,"lon":-105.25,"ground":"1810 m"},
            {"lat":39.74,"lon":-105.245,"ground":"1862 m"}
        ],
        "height_agl": "80 m", "dem_name": "Copernicus GLO-30", "dem_accuracy": "4 m",
        "surface_model_acknowledged": "yes", "output_reference": "takeoff"
    });
    for (k, v) in extra.as_object().unwrap() {
        input[k] = v.clone();
    }
    call("drone.mission.terrain-following", &input)
}

#[test]
fn terrain_following_takeoff_elevation_has_the_ground_range() {
    // The same -500 m to 9,000 m the waypoints' ground elevations are held to.
    for bad in ["9001 m", "-501 m", "1e9 m", "40000 ft"] {
        let r = follow(json!({"takeoff_elevation": bad}));
        assert_eq!(r["error"]["code"], "INVALID_INPUT", "{bad}: {r}");
        assert_eq!(r["error"]["field"], "/takeoff_elevation", "{bad}: {r}");
    }
    for good in ["9000 m", "-500 m", "1810 m", "-420 m"] {
        let r = follow(json!({"takeoff_elevation": good}));
        assert_eq!(r["ok"], true, "{good}: {r}");
    }
    let r = follow(json!({"takeoff_elevation": "1810 m"}));
    assert_eq!(r["result"]["highest"]["value"], 147.0, "{r}");
}

#[test]
fn grid_missions_refuse_a_photo_spacing_too_wide_to_place() {
    // At 1e12 m the end photos sat 2e12 m out, where a double cannot place
    // them on the path to a micrometer, and the core panicked (a Wasm trap).
    let area = json!([{"lat":40.0,"lon":-105.0},{"lat":40.0,"lon":-104.99295},{"lat":40.00135,"lon":-104.99295},{"lat":40.00135,"lon":-105.0}]);
    for id in ["drone.mission.survey-grid", "drone.mission.crosshatch"] {
        for bad in ["1e12 m", "10001 m"] {
            let r = call(
                id,
                &json!({"area": area, "line_spacing": "52.5 m", "photo_spacing": bad}),
            );
            assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{id} {bad}: {r}");
            assert_eq!(r["error"]["field"], "/photo_spacing", "{id} {bad}: {r}");
        }
        let r = call(
            id,
            &json!({"area": area, "line_spacing": "52.5 m", "photo_spacing": "10000 m"}),
        );
        assert_eq!(r["ok"], true, "{id}: {r}");
    }
}
