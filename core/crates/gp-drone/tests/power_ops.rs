//! Drone slice 2: every spec scenario from endurance-and-power, operations-
//! reference, and the VLOS requirement.

use gp_drone::REGISTRY;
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

fn near(r: &Value, path: &str, want: f64, tol: f64) {
    let got = num(r, path);
    assert!(
        (got - want).abs() <= tol,
        "{path}: {got} vs {want} ± {tol}\n{r}"
    );
}

fn warns(r: &Value, code: &str) -> bool {
    r["meta"]["warnings"]
        .as_array()
        .is_some_and(|w| w.iter().any(|w| w["code"] == code))
}

#[test]
fn battery_energy() {
    let r = call(
        "drone.power.battery-energy",
        r#"{"capacity":"5870 mAh","voltage":"15.4 V"}"#,
    );
    near(&r, "result.energy.value", 90.4, 0.05);
    let r = call(
        "drone.power.battery-energy",
        r#"{"capacity":"5000 mAh","cells":4}"#,
    );
    near(&r, "result.voltage.value", 14.8, 1e-12);
    assert!(warns(&r, "NOMINAL_VALUE_USED"));
}

#[test]
fn c_rate_warning() {
    let r = call(
        "drone.power.battery-energy",
        r#"{"capacity":"2200 mAh","voltage":"11.1 V","power":"800 W","max_c_rate":25}"#,
    );
    near(&r, "result.c_rate", 800.0 / 11.1 / 2.2, 1e-9);
    assert!(warns(&r, "C_RATE_EXCEEDED"), "{r}");
    let r = call(
        "drone.power.battery-energy",
        r#"{"capacity":"2200 mAh","voltage":"11.1 V","power":"200 W","max_c_rate":25}"#,
    );
    assert!(!warns(&r, "C_RATE_EXCEEDED"));
}

#[test]
fn hover_power_at_sea_level() {
    let r = call(
        "drone.power.hover-power",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in"}"#,
    );
    near(&r, "result.disk_area.value", 0.1791, 0.00005);
    near(&r, "result.ideal_power.value", 76.8, 0.05);
    near(&r, "result.electrical_power.value", 150.6, 0.05);
}

#[test]
fn density_altitude_increases_power() {
    let sl = call(
        "drone.power.hover-power",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in"}"#,
    );
    let hi = call(
        "drone.power.hover-power",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","density_altitude":"8000 ft"}"#,
    );
    let ratio =
        num(&hi, "result.electrical_power.value") / num(&sl, "result.electrical_power.value");
    assert!((ratio - 1.128).abs() < 0.0005, "{ratio}");
    near(&hi, "result.density_factor", ratio, 1e-12);
}

#[test]
fn hover_power_scaling_invariants() {
    let power = |mass: f64, rotors: usize, diameter: f64| {
        num(
            &call(
                "drone.power.hover-power",
                &format!(
                    r#"{{"mass":"{mass} kg","rotors":{rotors},"rotor_diameter":"{diameter} m"}}"#
                ),
            ),
            "result.electrical_power.value",
        )
    };
    let base = power(2.0, 4, 0.3);
    assert!((power(4.0, 4, 0.3) - base * 2.0_f64.powf(1.5)).abs() < 1e-9);
    assert!((power(2.0, 4, 0.6) - base / 2.0).abs() < 1e-9);
    assert!((power(2.0, 16, 0.3) - base / 2.0).abs() < 1e-9);
}

#[test]
fn endurance_with_reserve() {
    let r = call(
        "drone.power.endurance",
        r#"{"energy":"90.4 Wh","usable":80,"power":"150.6 W"}"#,
    );
    near(&r, "result.hover_time.value", 28.8, 0.05);
    near(&r, "result.reserve_energy.value", 0.0, 1e-12);
    let r = call(
        "drone.power.endurance",
        r#"{"energy":"90.4 Wh","usable":80,"power":"150.6 W","reserve":20}"#,
    );
    near(&r, "result.hover_time.value", 28.8 * 0.8, 0.05);
    near(&r, "result.hover_time_no_reserve.value", 28.8, 0.05);
}

#[test]
fn cold_battery() {
    let r = call(
        "drone.power.endurance",
        r#"{"energy":"100 Wh","power":"100 W","battery_temperature":"0 degC"}"#,
    );
    near(&r, "result.derating_applied", 20.0, 1e-9);
    near(&r, "result.usable_energy.value", 80.0, 1e-9);
    assert!(warns(&r, "HEURISTIC_DERATING"));
    let r = call(
        "drone.power.endurance",
        r#"{"energy":"100 Wh","power":"100 W","battery_temperature":"25 degC"}"#,
    );
    assert!(!warns(&r, "HEURISTIC_DERATING"));
}

#[test]
fn maximum_payload() {
    let r = call(
        "drone.power.max-payload",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","usable_energy":"72 Wh","target_time":"20 min"}"#,
    );
    let extra = num(&r, "result.max_payload.value");
    assert!(extra > 0.0, "{r}");
    // Hovering at the maximum mass takes exactly the target time.
    let m = 1.4 + extra;
    let h = call(
        "drone.power.hover-power",
        &format!(r#"{{"mass":"{m} kg","rotors":4,"rotor_diameter":"9.4 in"}}"#),
    );
    near(
        &h,
        "result.electrical_power.value",
        72.0 * 60.0 / 20.0,
        1e-6,
    );
    let r = call(
        "drone.power.max-payload",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","usable_energy":"20 Wh","target_time":"20 min"}"#,
    );
    assert_eq!(r["error"]["code"], "NO_SOLUTION", "{r}");
}

#[test]
fn maximum_payload_inverts_the_published_payload_hover_fit() {
    let r = call(
        "drone.power.max-payload",
        r#"{"mass":"0.2 kg","rotors":4,"rotor_diameter":"0.054872655656933694 m","usable_energy":"20 Wh","target_time":"19.985598289204738 min","avionics_power":"10.6 W"}"#,
    );
    near(&r, "result.max_payload.value", 0.05, 1e-12);
    near(&r, "result.max_mass.value", 0.25, 1e-12);
    near(
        &r,
        "result.base_hover_time.value",
        20.0 * 60.0 / (10.6 + 12.88 * (0.2_f64 * 9.80665).powf(1.5)),
        1e-12,
    );
}

#[test]
fn maximum_mass_scales_with_available_power_to_two_thirds() {
    let run = |energy: f64| {
        call(
            "drone.power.max-payload",
            &format!(
                r#"{{"mass":"0.1 kg","rotors":4,"rotor_diameter":"12 in","usable_energy":"{energy} Wh","target_time":"20 min"}}"#
            ),
        )
    };
    let one = run(40.0);
    let two = run(80.0);
    near(
        &two,
        "result.max_mass.value",
        num(&one, "result.max_mass.value") * 2.0_f64.powf(2.0 / 3.0),
        1e-12,
    );
}

#[test]
fn maximum_payload_is_unchanged_by_equivalent_units_and_energy_time_scaling() {
    let base = call(
        "drone.power.max-payload",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","usable_energy":"72 Wh","target_time":"20 min"}"#,
    );
    let equivalent = call(
        "drone.power.max-payload",
        r#"{"mass":"1400 g","rotors":4,"rotor_diameter":"23.876 cm","usable_energy":"259200 J","target_time":"1200 s"}"#,
    );
    let doubled = call(
        "drone.power.max-payload",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","usable_energy":"144 Wh","target_time":"40 min"}"#,
    );
    for path in ["result.max_payload.value", "result.max_mass.value"] {
        near(&equivalent, path, num(&base, path), 1e-12);
        near(&doubled, path, num(&base, path), 1e-12);
    }
}

#[test]
fn lower_air_density_reduces_maximum_payload() {
    let sea = call(
        "drone.power.max-payload",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","usable_energy":"90 Wh","target_time":"20 min"}"#,
    );
    let high = call(
        "drone.power.max-payload",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","usable_energy":"90 Wh","target_time":"20 min","density_altitude":"8000 ft"}"#,
    );
    assert!(
        num(&high, "result.max_payload.value") < num(&sea, "result.max_payload.value"),
        "sea={sea}; high={high}"
    );
}

#[test]
fn headwind_return_and_cannot_return() {
    let r = call(
        "drone.power.rth-budget",
        r#"{"distance":"1.5 km","airspeed":"15 m/s","headwind":"10 m/s","power":"180 W","remaining_energy":"40 Wh","reserve_energy":"10 Wh"}"#,
    );
    near(&r, "result.return_groundspeed.value", 5.0, 1e-12);
    near(
        &r,
        "result.return_energy.value",
        180.0 * 300.0 / 3600.0,
        1e-9,
    );
    near(&r, "result.margin.value", 40.0 - 10.0 - 15.0, 1e-9);
    let r = call(
        "drone.power.rth-budget",
        r#"{"distance":"1.5 km","airspeed":"15 m/s","headwind":"15 m/s","power":"180 W","remaining_energy":"40 Wh"}"#,
    );
    assert_eq!(r["error"]["code"], "NO_SOLUTION", "{r}");
}

#[test]
fn rth_budget_matches_the_faa_headwind_example() {
    let r = call(
        "drone.power.rth-budget",
        r#"{"distance":"10 mi","airspeed":"134.4 mph","headwind":"30 mph","power":"200 W","remaining_energy":"100 Wh","reserve_energy":"20 Wh"}"#,
    );
    near(
        &r,
        "result.return_groundspeed.value",
        104.4 * 0.44704,
        1e-12,
    );
    let seconds = 10.0 * 1609.344 / (104.4 * 0.44704);
    near(&r, "result.return_time.value", seconds / 60.0, 1e-12);
    near(
        &r,
        "result.return_energy.value",
        200.0 * seconds / 3600.0,
        1e-12,
    );
}

#[test]
fn rth_energy_scales_with_distance_and_power() {
    let run = |distance: f64, power: f64| {
        call(
            "drone.power.rth-budget",
            &format!(
                r#"{{"distance":"{distance} km","airspeed":"15 m/s","headwind":"5 m/s","power":"{power} W","remaining_energy":"500 Wh"}}"#
            ),
        )
    };
    let base = run(1.0, 100.0);
    let distance = run(2.0, 100.0);
    let power = run(1.0, 200.0);
    near(
        &distance,
        "result.return_energy.value",
        2.0 * num(&base, "result.return_energy.value"),
        1e-12,
    );
    near(
        &power,
        "result.return_energy.value",
        2.0 * num(&base, "result.return_energy.value"),
        1e-12,
    );
}

#[test]
fn rth_round_trip_distance_is_symmetric_when_wind_reverses() {
    let headwind = call(
        "drone.power.rth-budget",
        r#"{"distance":"1 km","airspeed":"20 m/s","headwind":"5 m/s","power":"250 W","remaining_energy":"100 Wh","reserve_energy":"20 Wh"}"#,
    );
    let tailwind = call(
        "drone.power.rth-budget",
        r#"{"distance":"1 km","airspeed":"20 m/s","headwind":"-5 m/s","power":"250 W","remaining_energy":"100 Wh","reserve_energy":"20 Wh"}"#,
    );
    near(
        &tailwind,
        "result.max_round_trip_distance.value",
        num(&headwind, "result.max_round_trip_distance.value"),
        1e-12,
    );
}

#[test]
fn rth_budget_preserves_equivalent_units_and_refuses_negative_reserve() {
    let metric = call(
        "drone.power.rth-budget",
        r#"{"distance":"1500 m","airspeed":"15 m/s","headwind":"10 m/s","power":"180 W","remaining_energy":"40 Wh","reserve_energy":"10 Wh"}"#,
    );
    let equivalent = call(
        "drone.power.rth-budget",
        r#"{"distance":"1.5 km","airspeed":"54 km/h","headwind":"36 km/h","power":"0.18 kW","remaining_energy":"144 kJ","reserve_energy":"36 kJ"}"#,
    );
    for path in [
        "result.return_groundspeed.value",
        "result.return_time.value",
        "result.return_energy.value",
        "result.margin.value",
        "result.max_round_trip_distance.value",
    ] {
        near(&equivalent, path, num(&metric, path), 1e-12);
    }
    let invalid = call(
        "drone.power.rth-budget",
        r#"{"distance":"1 km","airspeed":"15 m/s","power":"180 W","remaining_energy":"40 Wh","reserve_energy":"-1 Wh"}"#,
    );
    assert_eq!(invalid["error"]["code"], "INVALID_INPUT", "{invalid}");
    assert_eq!(invalid["error"]["field"], "/reserve_energy", "{invalid}");
}

#[test]
fn near_a_structure() {
    let r = call(
        "drone.ops.part107-altitude",
        r#"{"structure_height":"300 ft","structure_distance":"200 ft"}"#,
    );
    near(&r, "result.max_agl.value", 700.0, 1e-9);
    assert!(
        r["result"]["basis"]
            .as_str()
            .unwrap()
            .contains("Within 400 ft")
    );
    let r = call(
        "drone.ops.part107-altitude",
        r#"{"structure_height":"300 ft","structure_distance":"450 ft"}"#,
    );
    near(&r, "result.max_agl.value", 400.0, 1e-9);
}

/// The limit is never below 400 ft, is exactly 400 ft beyond 400 ft from a
/// structure (400 ft itself counts as within), grows foot for foot with the
/// structure inside that radius, does not depend on the units typed, and the
/// MSL and ellipsoid ceilings are the AGL limit plus the ground elevation and
/// then the geoid height.
#[test]
fn part107_altitude_invariants() {
    const P: &str = "drone.ops.part107-altitude";
    let mut reached = 0;
    for h in [0.0, 1.0, 57.5, 200.0, 399.0, 400.0, 1000.0, 2063.0] {
        let mut last = f64::NEG_INFINITY;
        for d in [0.0, 10.0, 199.9, 399.99, 400.0, 400.01, 800.0, 5000.0] {
            let r = call(
                P,
                &format!(r#"{{"structure_height":"{h} ft","structure_distance":"{d} ft"}}"#),
            );
            let agl = num(&r, "result.max_agl.value");
            assert!(agl >= 400.0, "{r}");
            if d <= 400.0 {
                assert!((agl - (h + 400.0)).abs() < 1e-9, "{r}");
                last = agl;
            } else {
                assert!((agl - 400.0).abs() < 1e-9, "{r}");
            }
            let m = call(
                P,
                &format!(
                    r#"{{"structure_height":"{} m","structure_distance":"{} m"}}"#,
                    h * 0.3048,
                    d * 0.3048
                ),
            );
            assert!((num(&m, "result.max_agl.value") - agl).abs() < 1e-6, "{m}");
            reached += 1;
        }
        assert!(last >= 400.0 + h - 1e-9);
    }
    // Monotone in the structure height within the radius.
    let mut prev = 0.0;
    for h in (0..3000).step_by(50) {
        let r = call(
            P,
            &format!(r#"{{"structure_height":"{h} ft","structure_distance":"100 ft"}}"#),
        );
        let agl = num(&r, "result.max_agl.value");
        assert!(agl > prev);
        prev = agl;
    }
    for (g, n) in [
        (-282.0, -30.0),
        (0.0, 0.0),
        (5280.0, -17.0),
        (12000.0, 45.5),
    ] {
        let r = call(
            P,
            &format!(
                r#"{{"structure_height":"300 ft","structure_distance":"200 ft","ground_elevation":"{g} ft","geoid_height":"{n} m"}}"#
            ),
        );
        let agl = num(&r, "result.max_agl.value");
        let msl = num(&r, "result.max_msl.value");
        let hae = num(&r, "result.max_hae.value");
        assert!((msl - g - agl).abs() < 1e-9, "{r}");
        assert!((hae - msl - n / 0.3048).abs() < 1e-9, "{r}");
    }
    assert_eq!(reached, 64);
}

#[test]
fn msl_and_hae() {
    let r = call(
        "drone.ops.part107-altitude",
        r#"{"ground_elevation":"5280 ft","geoid_height":"-17 m"}"#,
    );
    near(&r, "result.max_msl.value", 5680.0, 1e-9);
    near(&r, "result.max_hae.value", 5680.0 - 17.0 / 0.3048, 1e-9);
}

#[test]
fn disclaimer_everywhere() {
    for (id, input) in [
        ("drone.ops.remote-id-reference", r#"{}"#),
        ("drone.ops.part108-proposed-reference", r#"{}"#),
        ("drone.ops.part107-altitude", r#"{}"#),
        ("drone.ops.speed-check", r#"{"airspeed":"40 mph"}"#),
        (
            "drone.ops.kinetic-energy",
            r#"{"mass":"1 kg","speed":"10 m/s"}"#,
        ),
        (
            "drone.ops.easa-subcategory",
            r#"{"mass":"0.2 kg","class_mark":"none"}"#,
        ),
    ] {
        let r = call(id, input);
        let n = r["result"]["notice"]
            .as_str()
            .unwrap_or_else(|| panic!("{id}: {r}"));
        assert!(
            n.starts_with("Summary of rules as of 2026-09-18. Not legal advice."),
            "{id}: {n}"
        );
        assert!(
            r["summary"].as_str().unwrap().contains("Not legal advice"),
            "{id}"
        );
    }
}

#[test]
fn dated_faa_references_keep_their_legal_status() {
    let remote_id = call("drone.ops.remote-id-reference", r#"{}"#);
    assert_eq!(remote_id["result"]["status"], "In force");
    assert_eq!(remote_id["result"]["effective_date"], "2024-03-16");
    assert!(
        remote_id["result"]["citation"]
            .as_str()
            .unwrap()
            .contains("Part 89")
    );

    let part_108 = call("drone.ops.part108-proposed-reference", r#"{}"#);
    assert_eq!(part_108["result"]["status"], "Proposed");
    assert!(
        part_108["result"]["citation"]
            .as_str()
            .unwrap()
            .contains("90 FR 38212")
    );
    assert!(
        part_108["summary"]
            .as_str()
            .unwrap()
            .contains("not an in-force compliance rule")
    );
}

#[test]
fn tailwind_pushes_over_the_limit() {
    let r = call(
        "drone.ops.speed-check",
        r#"{"airspeed":"90 mph","tailwind":"15 mph"}"#,
    );
    assert_eq!(r["result"]["status"], "over the limit");
    near(&r, "result.limit.value", 87.0 * 1852.0 / 1609.344, 1e-9);
}

#[test]
fn easa_c1_energy() {
    let r = call(
        "drone.ops.kinetic-energy",
        r#"{"mass":"0.9 kg","speed":"19 m/s"}"#,
    );
    near(&r, "result.energy.value", 162.5, 0.1);
    assert!(
        r["result"]["easa_c1"]
            .as_str()
            .unwrap()
            .contains("cannot meet C1")
    );
    near(
        &r,
        "result.energy_ft_lbf.value",
        162.45 / 1.3558179483314004,
        1e-9,
    );
}

#[test]
fn legacy_2_kg_drone() {
    let r = call(
        "drone.ops.easa-subcategory",
        r#"{"mass":"2 kg","class_mark":"none"}"#,
    );
    assert_eq!(r["result"]["available"], "A3");
    assert!(
        r["result"]["rules"][0]["rule"]
            .as_str()
            .unwrap()
            .contains("150 m")
    );
    let r = call(
        "drone.ops.easa-subcategory",
        r#"{"mass":"3 kg","class_mark":"c2"}"#,
    );
    assert_eq!(r["result"]["available"], "A2 and A3");
    let r = call(
        "drone.ops.easa-subcategory",
        r#"{"mass":"10 kg","class_mark":"c5"}"#,
    );
    assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN");
}

#[test]
fn vlos_small_multirotor_and_mission() {
    let r = call(
        "drone.sensors.vlos",
        r#"{"characteristic_dimension":"0.35 m","farthest_distance":"400 m"}"#,
    );
    near(&r, "result.alos.value", 134.45, 1e-9);
    assert_eq!(
        r["result"]["mission_status"],
        "Beyond VLOS guidance by 266 m"
    );
    assert!(
        r["result"]["label"]
            .as_str()
            .unwrap()
            .contains("Part 107 sets no numeric VLOS")
    );
    let r = call(
        "drone.sensors.vlos",
        r#"{"characteristic_dimension":"1 m","ground_visibility":"1 km"}"#,
    );
    near(&r, "result.vlos.value", 300.0, 1e-9);
}

#[test]
fn battery_energy_invariants() {
    // Energy is linear in capacity and voltage, Ah and mAh agree, a cell
    // count gives the same answer as its nominal voltage, and usable energy
    // is the energy between the depth-of-discharge limit and the reserve.
    let e = |inp: &str| {
        num(
            &call("drone.power.battery-energy", inp),
            "result.energy.value",
        )
    };
    for (c, v) in [(5870.0, 15.4), (2200.0, 11.1), (16000.0, 51.8)] {
        let base = e(&format!(r#"{{"capacity":"{c} mAh","voltage":"{v} V"}}"#));
        assert!((base - c / 1000.0 * v).abs() < 1e-9);
        assert!(
            (e(&format!(
                r#"{{"capacity":"{} mAh","voltage":"{v} V"}}"#,
                2.0 * c
            )) - 2.0 * base)
                .abs()
                < 1e-9
        );
        assert!(
            (e(&format!(
                r#"{{"capacity":"{c} mAh","voltage":"{} V"}}"#,
                3.0 * v
            )) - 3.0 * base)
                .abs()
                < 1e-9
        );
        assert!(
            (e(&format!(
                r#"{{"capacity":"{} Ah","voltage":"{v} V"}}"#,
                c / 1000.0
            )) - base)
                .abs()
                < 1e-9
        );
    }
    for (n, chem, per) in [(4, "lipo", 3.7), (6, "li-ion", 3.6)] {
        let by_cells = e(&format!(
            r#"{{"capacity":"5000 mAh","cells":{n},"chemistry":"{chem}"}}"#
        ));
        let by_volts = e(&format!(
            r#"{{"capacity":"5000 mAh","voltage":"{} V"}}"#,
            f64::from(n) * per
        ));
        assert!((by_cells - by_volts).abs() < 1e-9);
    }
    for (dod, res) in [(100.0, 0.0), (80.0, 20.0), (90.0, 45.0)] {
        let r = call(
            "drone.power.battery-energy",
            &format!(
                r#"{{"capacity":"5000 mAh","voltage":"22.2 V","depth_of_discharge":{dod},"reserve":{res}}}"#
            ),
        );
        let full = num(&r, "result.energy.value");
        assert!((num(&r, "result.usable_energy.value") - full * (dod - res) / 100.0).abs() < 1e-9);
    }
}

#[test]
fn vlos_invariants() {
    // VLOS is the smaller of ALOS and DLOS; ALOS grows linearly with size at
    // 327 (multirotor) or 490 (fixed wing) per meter; DLOS is 0.3 × ground
    // visibility; and the margin is VLOS minus the farthest planned point.
    let v = |cd: f64, kind: &str, gv: f64, far: Option<f64>| {
        let mut inp = format!(
            r#"{{"characteristic_dimension":"{cd} m","aircraft_type":"{kind}","ground_visibility":"{gv} km""#
        );
        if let Some(f) = far {
            inp += &format!(r#","farthest_distance":"{f} m""#);
        }
        call("drone.sensors.vlos", &(inp + "}"))
    };
    for (kind, slope) in [("multirotor", 327.0), ("fixed-wing", 490.0)] {
        for gv in [0.5, 2.0, 5.0] {
            let (a, b) = (v(1.0, kind, gv, None), v(2.5, kind, gv, None));
            let (a1, a2) = (num(&a, "result.alos.value"), num(&b, "result.alos.value"));
            assert!((a2 - a1 - 1.5 * slope).abs() < 1e-9);
            for r in [&a, &b] {
                let (al, dl, vl) = (
                    num(r, "result.alos.value"),
                    num(r, "result.dlos.value"),
                    num(r, "result.vlos.value"),
                );
                assert!((dl - 300.0 * gv).abs() < 1e-9);
                assert_eq!(vl, al.min(dl));
            }
        }
        let r = v(1.2, kind, 5.0, Some(250.0));
        assert!(
            (num(&r, "result.margin.value") - (num(&r, "result.vlos.value") - 250.0)).abs() < 1e-9
        );
        // Visibility counts up to 5 km, so VLOS stops at 1,500 m however large the aircraft.
        assert_eq!(num(&v(20.0, kind, 12.0, None), "result.vlos.value"), 1500.0);
        let none = call(
            "drone.sensors.vlos",
            &format!(r#"{{"characteristic_dimension":"20 m","aircraft_type":"{kind}"}}"#),
        );
        assert_eq!(num(&none, "result.vlos.value"), 1500.0);
    }
}

#[test]
fn peukert_off_by_default() {
    let r = call(
        "drone.power.endurance",
        r#"{"energy":"100 Wh","power":"150 W"}"#,
    );
    near(&r, "result.hover_time.value", 40.0, 1e-9);
    assert!(r["result"].get("peukert_factor").is_none(), "{r}");
    assert!(!warns(&r, "HEURISTIC_PEUKERT"));
    // Entered, it is applied and labeled.
    let r = call(
        "drone.power.endurance",
        r#"{"energy":"100 Wh","power":"150 W","peukert":1.05}"#,
    );
    near(
        &r,
        "result.peukert_factor",
        (100.0_f64 / 150.0).powf(0.05),
        1e-12,
    );
    assert!(warns(&r, "HEURISTIC_PEUKERT"));
    // A rated time without an exponent is refused, not silently ignored.
    let r = call(
        "drone.power.endurance",
        r#"{"energy":"100 Wh","power":"150 W","rated_time":"1 h"}"#,
    );
    assert_eq!(r["error"]["field"], "/rated_time", "{r}");
}

#[test]
fn calibration_round_trips_through_hover_power() {
    let r = call(
        "drone.power.calibrate-hover",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","energy_used":"40 Wh","hover_time":"15 min"}"#,
    );
    near(&r, "result.measured_power.value", 160.0, 1e-9);
    let fm = num(&r, "result.figure_of_merit");
    // Fed back into the hover tool at the same efficiency, it predicts the measured power.
    let h = call(
        "drone.power.hover-power",
        &format!(
            r#"{{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","figure_of_merit":{fm}}}"#
        ),
    );
    near(&h, "result.electrical_power.value", 160.0, 1e-9);
}

#[test]
fn calibration_recovers_hover_parameters_across_aircraft() {
    for (mass, rotors, diameter, fm, efficiency, avionics, atmosphere) in [
        ("0.9 kg", 4, "7 in", 0.5, 0.8, 0.0, ""),
        (
            "3 kg",
            6,
            "15 in",
            0.7,
            0.9,
            12.0,
            r#","altitude":"5000 ft","temperature":"30 degC""#,
        ),
        (
            "25 kg",
            8,
            "30 in",
            0.6,
            1.0,
            30.0,
            r#","density_altitude":"8000 ft""#,
        ),
    ] {
        let hover = call(
            "drone.power.hover-power",
            &format!(
                r#"{{"mass":"{mass}","rotors":{rotors},"rotor_diameter":"{diameter}","figure_of_merit":{fm},"efficiency":{efficiency},"avionics_power":"{avionics} W"{atmosphere}}}"#
            ),
        );
        let power = num(&hover, "result.electrical_power.value");
        let calibration = call(
            "drone.power.calibrate-hover",
            &format!(
                r#"{{"mass":"{mass}","rotors":{rotors},"rotor_diameter":"{diameter}","energy_used":"{power} Wh","hover_time":"1 h","avionics_power":"{avionics} W","efficiency":{efficiency}{atmosphere}}}"#
            ),
        );
        near(&calibration, "result.fm_eta", fm * efficiency, 1e-12);
        near(&calibration, "result.figure_of_merit", fm, 1e-12);
    }
}

#[test]
fn calibration_units_do_not_change_the_result() {
    let wh = call(
        "drone.power.calibrate-hover",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","energy_used":"40 Wh","hover_time":"15 min"}"#,
    );
    let joules = call(
        "drone.power.calibrate-hover",
        r#"{"mass":"1400 g","rotors":4,"rotor_diameter":"23.876 cm","energy_used":"144000 J","hover_time":"900 s"}"#,
    );
    for path in [
        "result.fm_eta",
        "result.figure_of_merit",
        "result.measured_power.value",
        "result.ideal_power.value",
    ] {
        near(&joules, path, num(&wh, path), 1e-12);
    }
}

#[test]
fn calibration_subtracts_non_lift_power_before_back_solving() {
    let base = call(
        "drone.power.calibrate-hover",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","energy_used":"40 Wh","hover_time":"15 min"}"#,
    );
    let avionics = call(
        "drone.power.calibrate-hover",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","energy_used":"40 Wh","hover_time":"15 min","avionics_power":"25 W"}"#,
    );
    let ideal = num(&base, "result.ideal_power.value");
    near(&base, "result.fm_eta", ideal / 160.0, 1e-12);
    near(&avionics, "result.fm_eta", ideal / 135.0, 1e-12);
}

#[test]
fn payload_impact_matches_the_published_payload_hover_fit() {
    let result = call(
        "drone.power.payload-impact",
        r#"{"mass":"0.2 kg","rotors":4,"rotor_diameter":"0.054872655656933694 m","payload_mass":"0.05 kg","usable_energy":"20 Wh","avionics_power":"10.6 W"}"#,
    );
    let fitted_power = |mass: f64| 10.6 + 12.88 * (mass * 9.80665).powf(1.5);
    let p0 = fitted_power(0.2);
    let p1 = fitted_power(0.25);
    near(&result, "result.power_with.value", p1, 1e-12);
    near(&result, "result.power_increase.value", p1 - p0, 1e-12);
    near(
        &result,
        "result.hover_time_without.value",
        20.0 * 60.0 / p0,
        1e-12,
    );
    near(
        &result,
        "result.hover_time_with.value",
        20.0 * 60.0 / p1,
        1e-12,
    );
}

#[test]
fn payload_lift_power_follows_mass_to_the_three_halves_power() {
    for (mass, payload) in [(0.8_f64, 0.2), (1.4, 0.3), (6.5, 1.5)] {
        let result = call(
            "drone.power.payload-impact",
            &format!(
                r#"{{"mass":"{mass} kg","rotors":4,"rotor_diameter":"12 in","payload_mass":"{payload} kg","usable_energy":"100 Wh"}}"#
            ),
        );
        let with = num(&result, "result.power_with.value");
        let without = with - num(&result, "result.power_increase.value");
        assert!((with / without - ((mass + payload) / mass).powf(1.5)).abs() < 1e-12);
    }
}

#[test]
fn payload_electrical_draw_is_added_separately() {
    let no_draw = call(
        "drone.power.payload-impact",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","payload_mass":"0.3 kg","usable_energy":"72 Wh"}"#,
    );
    let draw = call(
        "drone.power.payload-impact",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","payload_mass":"0.3 kg","usable_energy":"72 Wh","payload_power":"25 W"}"#,
    );
    near(
        &draw,
        "result.power_with.value",
        num(&no_draw, "result.power_with.value") + 25.0,
        1e-12,
    );
    near(
        &draw,
        "result.power_increase.value",
        num(&no_draw, "result.power_increase.value") + 25.0,
        1e-12,
    );
    near(
        &draw,
        "result.hover_time_without.value",
        num(&no_draw, "result.hover_time_without.value"),
        1e-12,
    );
}

#[test]
fn payload_time_scales_with_energy_and_zero_payload_has_zero_cost() {
    let base = call(
        "drone.power.payload-impact",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","payload_mass":"0.3 kg","usable_energy":"72 Wh"}"#,
    );
    let doubled = call(
        "drone.power.payload-impact",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","payload_mass":"0.3 kg","usable_energy":"144 Wh"}"#,
    );
    for path in [
        "result.hover_time_with.value",
        "result.hover_time_without.value",
        "result.time_lost.value",
    ] {
        near(&doubled, path, 2.0 * num(&base, path), 1e-12);
    }
    let zero = call(
        "drone.power.payload-impact",
        r#"{"mass":"1.4 kg","rotors":4,"rotor_diameter":"9.4 in","payload_mass":"0 kg","usable_energy":"72 Wh"}"#,
    );
    near(&zero, "result.time_lost.value", 0.0, 0.0);
    near(&zero, "result.power_increase.value", 0.0, 0.0);
    near(&zero, "result.power_increase_percent", 0.0, 0.0);
}

#[test]
fn endurance_invariants() {
    // Time is energy over power: linear in energy, inverse in power, and the
    // usable share, derating, and reserve each scale it by their own factor.
    // The reserve is a share of the usable energy, and the two times differ
    // by exactly that share. Range is time × groundspeed, and fed the usable
    // energy from the battery tool, the time is that energy over the power.
    let t = |inp: &str| {
        num(
            &call("drone.power.endurance", inp),
            "result.hover_time.value",
        )
    };
    for (e, p) in [(90.4, 150.6), (45.0, 60.0), (500.0, 1200.0)] {
        let base = t(&format!(r#"{{"energy":"{e} Wh","power":"{p} W"}}"#));
        assert!((base - e / p * 60.0).abs() < 1e-9);
        assert!(
            (t(&format!(r#"{{"energy":"{} Wh","power":"{p} W"}}"#, 2.0 * e)) - 2.0 * base).abs()
                < 1e-9
        );
        assert!(
            (t(&format!(r#"{{"energy":"{e} Wh","power":"{} W"}}"#, 4.0 * p)) - base / 4.0).abs()
                < 1e-9
        );
        for (u, d, r) in [(80.0, 0.0, 20.0), (90.0, 15.0, 30.0), (100.0, 50.0, 0.0)] {
            let res = call(
                "drone.power.endurance",
                &format!(
                    r#"{{"energy":"{e} Wh","power":"{p} W","usable":{u},"derating":{d},"reserve":{r},"groundspeed":"10 m/s"}}"#
                ),
            );
            let f = u / 100.0 * (1.0 - d / 100.0);
            let h = num(&res, "result.hover_time.value");
            assert!((h - base * f * (1.0 - r / 100.0)).abs() < 1e-9);
            assert!(
                (num(&res, "result.hover_time_no_reserve.value") * (1.0 - r / 100.0) - h).abs()
                    < 1e-9
            );
            assert!(
                (num(&res, "result.usable_energy.value") * r / 100.0
                    - num(&res, "result.reserve_energy.value"))
                .abs()
                    < 1e-9
            );
            assert!((num(&res, "result.range.value") - h * 60.0 * 10.0 / 1000.0).abs() < 1e-9);
        }
    }
    // Colder never flies longer; the heuristic is flat from 20 °C up, warns
    // only below it, and is capped at 50%.
    let cold = |c: f64| {
        call(
            "drone.power.endurance",
            &format!(r#"{{"energy":"100 Wh","power":"100 W","battery_temperature":"{c} degC"}}"#),
        )
    };
    let mut prev = f64::INFINITY;
    for c in [40.0, 20.0, 15.0, 0.0, -10.0, -30.0, -60.0] {
        let r = cold(c);
        let h = num(&r, "result.hover_time.value");
        assert!(h <= prev, "{c}: {h} > {prev}");
        prev = h;
        assert_eq!(warns(&r, "HEURISTIC_DERATING"), c < 20.0, "{c}\n{r}");
    }
    near(&cold(-60.0), "result.derating_applied", 50.0, 1e-9);
    // Chained from the battery tool, the time is its usable energy over the power.
    let b = call(
        "drone.power.battery-energy",
        r#"{"capacity":"5870 mAh","voltage":"15.4 V","depth_of_discharge":80,"reserve":20}"#,
    );
    let usable = num(&b, "result.usable_energy.value");
    near(
        &call(
            "drone.power.endurance",
            &format!(r#"{{"energy":"{usable} Wh","power":"150.6 W"}}"#),
        ),
        "result.hover_time.value",
        usable / 150.6 * 60.0,
        1e-9,
    );
}

#[test]
fn speed_check_invariants() {
    // Groundspeed is the airspeed plus the wind along the track, the margin is
    // the limit less the groundspeed, and the status turns over exactly where
    // the margin changes sign: 87 kt is within the limit, anything more is over.
    for airspeed in [0.0, 20.0, 60.0, 86.9, 87.0, 87.1, 120.0] {
        for tailwind in [-30.0, -5.0, 0.0, 0.05, 12.0] {
            let r = call(
                "drone.ops.speed-check",
                &format!(r#"{{"airspeed":"{airspeed} kt","tailwind":"{tailwind} kt"}}"#),
            );
            let gs = (airspeed + tailwind) * 1852.0 / 1609.344;
            let limit = 87.0 * 1852.0 / 1609.344;
            near(&r, "result.limit.value", limit, 1e-9);
            near(&r, "result.margin.value", limit - gs, 1e-9);
            near(&r, "result.groundspeed.value", gs.max(0.0), 1e-9);
            let over = airspeed + tailwind > 87.0;
            assert_eq!(
                r["result"]["status"],
                if over {
                    "over the limit"
                } else {
                    "within the limit"
                },
                "{airspeed} kt with {tailwind} kt"
            );
        }
    }
}

#[test]
fn kinetic_energy_invariants() {
    // Energy is half the mass times the speed squared: linear in mass,
    // quadratic in speed, the same in joules and foot-pounds. The C1 screen
    // turns on 900 g and then on 80 J, and the category 2 screen on 11 ft-lb.
    let ke = |mass: f64, speed: f64| {
        call(
            "drone.ops.kinetic-energy",
            &format!(r#"{{"mass":"{mass} kg","speed":"{speed} m/s"}}"#),
        )
    };
    let base = num(&ke(1.2, 10.0), "result.energy.value");
    assert!((base - 60.0).abs() < 1e-9);
    assert!((num(&ke(2.4, 10.0), "result.energy.value") - 2.0 * base).abs() < 1e-9);
    assert!((num(&ke(1.2, 20.0), "result.energy.value") - 4.0 * base).abs() < 1e-9);
    let r = ke(1.2, 10.0);
    assert!((num(&r, "result.energy_ft_lbf.value") * 1.355_817_948_331_400_4 - base).abs() < 1e-9);
    let c1 = |mass: f64, speed: f64| {
        ke(mass, speed)["result"]["easa_c1"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert!(
        c1(0.899, 30.0).starts_with("Under 900 g"),
        "light, whatever the energy"
    );
    assert!(c1(0.9, 13.3).contains("is under"), "900 g at 79.6 J");
    assert!(c1(0.9, 13.4).contains("cannot meet C1"), "900 g at 80.8 J");
    let cat2 = |mass: f64, speed: f64| {
        ke(mass, speed)["result"]["faa_category_2"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    // 11 ft-lb is 14.914 J: 0.3 kg reaches it between 9.9 and 10.0 m/s.
    assert!(cat2(0.3, 9.9).contains("at or under"));
    assert!(cat2(0.3, 10.0).contains("above"));
}

#[test]
fn easa_subcategory_invariants() {
    // The answer depends on the class mark alone for labeled drones, turns at
    // 250 g for unlabeled ones, always includes A3 inside the open category,
    // lists one rule per subcategory, and stops at 25 kg and at C5 and C6.
    let run = |mass: &str, class: &str| {
        call(
            "drone.ops.easa-subcategory",
            &format!(r#"{{"mass":"{mass}","class_mark":"{class}"}}"#),
        )
    };
    for (class, want) in [
        ("c0", "A1 and A3"),
        ("c1", "A1 and A3"),
        ("c2", "A2 and A3"),
        ("c3", "A3"),
        ("c4", "A3"),
    ] {
        for mass in ["0.1 kg", "0.8 kg", "3 kg", "20 kg"] {
            let r = run(mass, class);
            assert_eq!(r["result"]["available"], want, "{class} at {mass}");
            let rules = r["result"]["rules"].as_array().unwrap();
            assert_eq!(rules.len(), want.split(" and ").count());
            assert_eq!(rules.last().unwrap()["subcategory"], "A3");
        }
    }
    assert_eq!(run("249.9 g", "none")["result"]["available"], "A1 and A3");
    assert_eq!(run("250 g", "none")["result"]["available"], "A3");
    for (mass, class, field) in [
        ("25 kg", "none", "/mass"),
        ("25 kg", "c3", "/mass"),
        ("1 kg", "c5", "/class_mark"),
        ("1 kg", "c6", "/class_mark"),
    ] {
        let r = run(mass, class);
        assert_eq!(r["error"]["code"], "OUT_OF_DOMAIN", "{mass} {class}: {r}");
        assert_eq!(r["error"]["field"], field);
    }
}

/// The MSL scenario with a site in place of a typed geoid height: the HAE
/// limit adds EGM96 N there. GeographicLib GeoidEval (egm96-15, cubic) gives
/// N = -16.9928 m at 39.7392, -104.9903.
#[test]
fn hae_from_the_site_geoid() {
    gp_base::assets::put(
        "egm96-15@2009-08-29/egm96-15.pgm",
        include_bytes!("../../../../assets/data/egm96-15/2009-08-29/egm96-15.pgm"),
    );
    for id in ["drone.ops.part107-altitude", "drone.ops.structure-altitude"] {
        let r = call(
            id,
            r#"{"structure_height":"0 ft","structure_distance":"1000 ft","ground_elevation":"5280 ft","lat":39.7392,"lon":-104.9903}"#,
        );
        near(&r, "result.max_msl.value", 5680.0, 1e-9);
        near(
            &r,
            "result.max_hae.value",
            5680.0 - 16.9928 / 0.3048,
            0.00005 / 0.3048 + 1e-9,
        );
        let used = r["result"]["geoid_used"].as_str().unwrap();
        assert!(used.contains("EGM96"), "{used}");
        // An entered geoid height takes the place of the model, and says so.
        let r = call(
            id,
            r#"{"structure_height":"0 ft","structure_distance":"1000 ft","ground_elevation":"5280 ft","geoid_height":"-17 m","lat":39.7392,"lon":-104.9903}"#,
        );
        near(&r, "result.max_hae.value", 5680.0 - 17.0 / 0.3048, 1e-9);
        assert!(
            r["result"]["geoid_used"]
                .as_str()
                .unwrap()
                .contains("entered")
        );
        // No ground elevation, no MSL or HAE limit, site or not.
        let r = call(
            id,
            r#"{"structure_height":"0 ft","structure_distance":"1000 ft","lat":39.7392,"lon":-104.9903}"#,
        );
        assert!(r["result"].get("max_hae").is_none(), "{r}");
    }
}

/// The structure operation is the Part 107 limit with the structure required:
/// over 6 heights × 7 distances × 3 ground elevations it returns the general
/// tool's whole result, never less than 400 ft above ground, rising foot for
/// foot with the structure inside the 400 ft radius and ignoring it outside,
/// with the MSL limit the AGL limit plus the ground elevation.
#[test]
fn structure_altitude_invariants() {
    let mut reached = 0;
    for h in [0.0, 35.0, 200.0, 400.0, 1150.0, 2063.0] {
        for d in [0.0, 120.0, 250.0, 399.9, 400.0, 400.1, 3000.0] {
            for g in [
                "",
                r#","ground_elevation":"-282 ft""#,
                r#","ground_elevation":"5280 ft""#,
            ] {
                let input =
                    format!(r#"{{"structure_height":"{h} ft","structure_distance":"{d} ft"{g}}}"#);
                let named = call("drone.ops.structure-altitude", &input);
                let general = call("drone.ops.part107-altitude", &input);
                assert_eq!(named["result"], general["result"], "{input}");
                let agl = num(&named, "result.max_agl.value");
                assert!(agl >= 400.0);
                let want = if d <= 400.0 { h + 400.0 } else { 400.0 };
                assert!((agl - want).abs() < 1e-9, "{named}");
                if !g.is_empty() {
                    let ground: f64 = g
                        .split('"')
                        .nth(3)
                        .unwrap()
                        .trim_end_matches(" ft")
                        .parse()
                        .unwrap();
                    assert!((num(&named, "result.max_msl.value") - ground - agl).abs() < 1e-9);
                }
                reached += 1;
            }
        }
    }
    assert_eq!(reached, 126);
    // Both values are required here, unlike the general tool.
    assert_eq!(
        call(
            "drone.ops.structure-altitude",
            r#"{"structure_height":"300 ft"}"#
        )["ok"],
        false
    );
}
