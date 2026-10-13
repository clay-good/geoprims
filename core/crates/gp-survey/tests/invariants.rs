//! Invariants of the survey tools promoted to stable: properties that must
//! hold for any input, beside the golden vectors.

use gp_survey::REGISTRY;
use serde_json::{Value, json};

fn call(id: &str, input: &Value) -> Value {
    serde_json::from_str(&REGISTRY.invoke(id, &input.to_string())).expect("envelope is JSON")
}

fn num(r: &Value, path: &str) -> f64 {
    path.split('.')
        .fold(r, |v, k| {
            if let Ok(i) = k.parse::<usize>() {
                &v[i]
            } else {
                &v[k]
            }
        })
        .as_f64()
        .unwrap_or_else(|| panic!("{path} missing in {r}"))
}

#[test]
fn localization_invariants() {
    // Local points pushed through a known scale, rotation, and shift.
    let local = [
        (5000.0, 5000.0),
        (5210.5, 6033.25),
        (6120.0, 5388.75),
        (5777.0, 4712.5),
        (4690.25, 5480.0),
    ];
    let fit = |scale: f64, rot: f64, te: f64, tn: f64, bump: &[(f64, f64)], model: &str| {
        let (s, c) = rot.to_radians().sin_cos();
        let pairs: Vec<Value> = local
            .iter()
            .enumerate()
            .map(|(i, &(e, n))| {
                let (de, dn) = bump.get(i).copied().unwrap_or((0.0, 0.0));
                json!({"local_e": format!("{e} m"), "local_n": format!("{n} m"),
                    "grid_e": format!("{} m", scale * (c * e - s * n) + te + de),
                    "grid_n": format!("{} m", scale * (s * e + c * n) + tn + dn)})
            })
            .collect();
        let r = call(
            "survey.gnss.localization",
            &json!({"pairs": pairs, "model": model}),
        );
        assert_eq!(r["ok"], true, "{r}");
        r
    };
    for (scale, rot, te, tn) in [
        (0.99997, 1.5, 956_000.0, 463_000.0),
        (1.0002, -134.0, 250_000.0, 4_100_000.0),
        (1.0, 0.0, 0.0, 0.0),
        (0.9996, 179.5, -3000.0, 12.5),
    ] {
        // Exact data: the fit returns what built it, with no residual, and the
        // affine fit finds the same similarity.
        for model in ["similarity", "affine"] {
            let r = fit(scale, rot, te, tn, &[], model);
            assert!((num(&r, "result.scale") - scale).abs() < 1e-9, "{r}");
            let d = (num(&r, "result.rotation.value") - rot + 540.0).rem_euclid(360.0) - 180.0;
            assert!(d.abs() < 1e-7, "{r}");
            assert!((num(&r, "result.shift_e.value") - te).abs() < 1e-4, "{r}");
            assert!((num(&r, "result.shift_n.value") - tn).abs() < 1e-4, "{r}");
            assert!(num(&r, "result.rms.value") < 1e-6, "{r}");
            assert!((num(&r, "result.a") - num(&r, "result.d")).abs() < 1e-9);
            assert!((num(&r, "result.b") + num(&r, "result.c")).abs() < 1e-9);
        }
        // Disturbed data: the residuals balance, their RMS is the reported
        // one, each is the grid value less the fitted one, and the affine fit,
        // with two more unknowns, is never the worse.
        let bump = [
            (0.012, -0.008),
            (-0.02, 0.015),
            (0.004, 0.01),
            (0.009, -0.021),
            (-0.005, 0.004),
        ];
        let sim = fit(scale, rot, te, tn, &bump, "similarity");
        let aff = fit(scale, rot, te, tn, &bump, "affine");
        for r in [&sim, &aff] {
            let res = r["result"]["residuals"].as_array().unwrap();
            let (mut sn, mut se, mut sq) = (0.0, 0.0, 0.0);
            for (i, p) in res.iter().enumerate() {
                let (dn, de) = (
                    p["dn"]["value"].as_f64().unwrap(),
                    p["de"]["value"].as_f64().unwrap(),
                );
                sn += dn;
                se += de;
                sq += dn * dn + de * de;
                assert!((p["horizontal"]["value"].as_f64().unwrap() - dn.hypot(de)).abs() < 1e-9);
                let (e, n) = local[i];
                let (s, c) = rot.to_radians().sin_cos();
                let (ge, gn) = (
                    scale * (c * e - s * n) + te + bump[i].0,
                    scale * (s * e + c * n) + tn + bump[i].1,
                );
                let fe = num(r, "result.a") * e
                    + num(r, "result.b") * n
                    + num(r, "result.shift_e.value");
                let fnn = num(r, "result.c") * e
                    + num(r, "result.d") * n
                    + num(r, "result.shift_n.value");
                assert!(
                    (ge - fe - de).abs() < 1e-5 && (gn - fnn - dn).abs() < 1e-5,
                    "{r}"
                );
            }
            assert!(sn.abs() < 1e-6 && se.abs() < 1e-6, "{r}");
            assert!(
                (num(r, "result.rms.value") - (sq / 5.0).sqrt()).abs() < 1e-7,
                "{r}"
            );
        }
        assert!(num(&aff, "result.rms.value") <= num(&sim, "result.rms.value") + 1e-9);
        assert!(num(&sim, "result.rms.value") > 1e-3);
    }
}
