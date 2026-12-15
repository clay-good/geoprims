//! Terrain-aware overlap (add-drone-suite, drone/photogrammetry, "Terrain-aware
//! overlap"): a mission flown at a fixed height above takeoff sits closer to
//! the ground over high terrain, so each photo covers less and the planned
//! overlap shrinks there. Reports the worst-case overlap and GSD.

use gp_base::error::{ToolError, Warning};
use gp_base::json::Json;
use gp_base::tool::{Ctx, Example, Field, Kind, Layer, Precision, Q, Reference, Related, ToolDef};
use gp_base::units::Quantity as QT;

use crate::{mm_field, unit};

const WOLF: Reference = Reference {
    title: "Elements of Photogrammetry with Applications in GIS",
    issuer: "Wolf, P. R., Dewitt, B. A., and Wilkinson, B. E., McGraw-Hill",
    year: 2014,
    edition: "4th edition",
    locator: "Chapter 18 (flight planning: effect of terrain on overlap)",
    url: "https://www.accessengineeringlibrary.com/content/book/9780071761123",
};

const PRYOR: Reference = Reference {
    title: "Relationship of Topographic Relief, Flight Height, and Minimum and Maximum Overlap",
    issuer: "Pryor, W. T., Bureau of Public Roads, Highway Research Board Bulletin 228",
    year: 1959,
    edition: "Bulletin 228",
    locator: "pp. 31 and 36-37 (endlap at the datum and at the point of highest relief)",
    url: "https://onlinepubs.trb.org/Onlinepubs/hrbbulletin/228/228-005.pdf",
};

const fn pct(name: &'static str, title: &'static str, help: &'static str) -> Field {
    Field::new(
        name,
        title,
        help,
        Kind::Number {
            min: 0.0,
            max: 99.0,
        },
    )
}
const fn pct_out(name: &'static str, title: &'static str, help: &'static str) -> Field {
    Field::new(
        name,
        title,
        help,
        Kind::Number {
            min: -1e9,
            max: 100.0,
        },
    )
    .precision(Precision::Decimals(1))
}
const fn m_field(name: &'static str, title: &'static str, help: &'static str) -> Field {
    Field::new(
        name,
        title,
        help,
        Kind::Quantity {
            q: QT::Length,
            unit: "m",
        },
    )
}

/// A ground profile along the flight: heights read from a DEM, in order.
const PROFILE_ROW: &[Field] = &[
    m_field(
        "distance",
        "Distance along",
        "From the start of the line, like 250 m; optional",
    ),
    m_field(
        "elevation",
        "Ground elevation",
        "From your DEM, like 1,640 m above sea level",
    )
    .required(),
];

pub static TERRAIN_OVERLAP: ToolDef = ToolDef {
    id: "drone.photogrammetry.terrain-overlap",
    version: "1.1.0",
    stability: gp_base::tool::Stability::Stable,
    title: "Overlap over high terrain",
    summary: "A mission flown at one height above takeoff is closer to the ground over hills, so photos cover less and overlap drops. The lowest overlap and the height left over the highest ground.",
    aliases: &[
        "terrain overlap",
        "overlap over hills",
        "hill overlap loss",
        "terrain-aware overlap",
    ],
    keywords: &[
        "terrain",
        "hill",
        "overlap",
        "front overlap",
        "side overlap",
        "above takeoff",
        "AGL",
        "mapping",
        "worst case",
    ],
    inputs: &[
        m_field(
            "height",
            "Height above takeoff",
            "The mission's flight height, like 100 m",
        )
        .required()
        .core(),
        m_field(
            "highest_terrain",
            "Highest ground",
            "Its height above the takeoff point, like 40 m; or give a ground profile",
        )
        .core(),
        Field::new(
            "terrain_profile",
            "Ground profile",
            "Instead of the highest ground: elevations read from a DEM along the flight, one per line, like 1,640 m",
            Kind::List {
                items: PROFILE_ROW,
                min: 1,
                max: 10_000,
            },
        ),
        m_field(
            "takeoff_elevation",
            "Takeoff elevation",
            "On the profile's datum, like 1,600 m; 0 if the profile is already above takeoff",
        ),
        pct(
            "front_overlap",
            "Planned front overlap",
            "Percent over flat ground, like 75",
        )
        .required()
        .core(),
        pct(
            "side_overlap",
            "Planned side overlap",
            "Percent over flat ground, like 65",
        )
        .core(),
        pct(
            "target_overlap",
            "Lowest overlap you accept",
            "Percent, like 70; the planned overlap if left out",
        ),
        mm_field("sensor_width", "Sensor width", "For the GSD, like 13.2 mm"),
        mm_field("focal_length", "Focal length", "For the GSD, like 8.8 mm"),
        Field::new(
            "image_width",
            "Image width",
            "For the GSD: pixels across, like 5472",
            Kind::Number { min: 1.0, max: 1e6 },
        ),
    ],
    outputs: &[
        m_field(
            "effective_height",
            "Height over the highest ground",
            "Flight height minus the ground's height",
        )
        .precision(Precision::Decimals(1)),
        pct_out(
            "front_overlap_worst",
            "Front overlap there",
            "Percent; below zero means gaps between photos",
        ),
        pct_out(
            "side_overlap_worst",
            "Side overlap there",
            "Percent; below zero means gaps between lines",
        )
        .optional(),
        Field::new(
            "gsd_worst",
            "GSD there",
            "Finer than planned, since the ground is closer",
            Kind::Quantity {
                q: QT::Length,
                unit: "cm",
            },
        )
        .precision(Precision::Decimals(2))
        .optional(),
        Field::new(
            "gsd_takeoff",
            "GSD at takeoff level",
            "As planned",
            Kind::Quantity {
                q: QT::Length,
                unit: "cm",
            },
        )
        .precision(Precision::Decimals(2))
        .optional(),
        m_field(
            "min_height",
            "Height for the lowest overlap",
            "Above takeoff, with spacing replanned there, to hold the lowest overlap you accept",
        )
        .precision(Precision::Decimals(1))
        .optional(),
        m_field(
            "highest_terrain_used",
            "Highest ground on the profile",
            "Above takeoff",
        )
        .precision(Precision::Decimals(1))
        .optional(),
        m_field(
            "highest_at",
            "Where",
            "Distance along the profile to the highest ground",
        )
        .precision(Precision::Decimals(1))
        .optional(),
    ],
    errors: &[],
    warnings: &["OVERLAP_BELOW_TARGET"],
    model: "The footprint scales with height above the ground, h − t, while photo and line spacing stay fixed from the flat plan at h. Overlap there = 1 − (1 − o)·h/(h − t); GSD = pixel pitch × (h − t)/f. The height that keeps overlap o_min at the terrain solves (1 − o)·h/(h − t) = 1 − o_min for h, with spacing replanned at that height (Wolf, Dewitt & Wilkinson 2014, ch. 18)",
    accuracy: "Exact for a vertical camera over the stated highest ground. From a profile, only as good as the DEM and its spacing: a peak between samples is missed",
    when_to_use: "Use this before you fly a mapping mission over hills at one height above the takeoff point. It shows how much front and side overlap is left over the highest ground, and the height to fly instead so the overlap there stays at the lowest value your processing software accepts. Enter the highest ground, or paste a profile of elevations read from a DEM.",
    limitations: "It checks the highest point, entered or found on the profile you paste, and assumes a camera pointing straight down. It does not read a DEM for you, and a peak between profile samples is missed. Trees and buildings on the high ground bring the surface even closer. Flying higher to hold overlap also coarsens the GSD over low ground, and the new height must still fit your altitude limit. A terrain-following flight avoids the problem instead.",
    references: &[WOLF, PRYOR],
    examples: &[
        Example {
            id: "primary",
            title: "100 m above takeoff over a 40 m hill at 75/65 overlap",
            input: r#"{"height":"100 m","highest_terrain":"40 m","front_overlap":75,"side_overlap":65}"#,
            source: "add-drone-suite hill scenario",
        },
        Example {
            id: "profile",
            title: "A DEM profile across a ridge, takeoff at 1,600 m",
            input: r#"{"height":"120 m","terrain_profile":[{"distance":"0 m","elevation":"1600 m"},{"distance":"200 m","elevation":"1618 m"},{"distance":"400 m","elevation":"1645 m"},{"distance":"600 m","elevation":"1631 m"},{"distance":"800 m","elevation":"1607 m"}],"takeoff_elevation":"1600 m","front_overlap":80,"side_overlap":70,"target_overlap":70}"#,
            source: "Pryor 1959 relation at the profile's highest sample, 45 m above takeoff",
        },
        Example {
            id: "pryor-1959",
            title: "65% endlap at the low ground, 20,000 ft up, 4,444 ft of relief",
            input: r#"{"height":"20000 ft","highest_terrain":"4444 ft","front_overlap":65,"target_overlap":55}"#,
            source: "Pryor 1959, Highway Research Board Bulletin 228, p. 31: 55% endlap at the highest relief",
        },
    ],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "drone.photogrammetry.trigger",
            reason: "parent",
        },
        Related {
            id: "drone.photogrammetry.gsd",
            reason: "next",
        },
        Related {
            id: "drone.photogrammetry.altitude-for-gsd",
            reason: "next",
        },
        Related {
            id: "drone.ops.part107-altitude",
            reason: "next",
        },
    ],
    sentence: "Over the highest ground the drone is {effective_height} up, and front overlap drops to {front_overlap_worst} percent.",
    limits: &[("batchRows", 10_000)],
    run: run_terrain,
    ..ToolDef::BLANK
};

fn run_terrain(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let m = unit(QT::Length, "m");
    let h = ctx.req_quantity("height")?.to(m);
    let profile = ctx.rows("terrain_profile")?;
    let (t, at) = match (ctx.quantity("highest_terrain")?, profile.is_empty()) {
        (Some(_), false) => {
            return Err(ToolError::invalid(
                "/terrain_profile",
                "Give the highest ground or a ground profile, not both.",
            ));
        }
        (Some(t), true) => (t.to(m), None),
        (None, true) => {
            return Err(ToolError::invalid(
                "/highest_terrain",
                "Give the highest ground above takeoff, or a ground profile from a DEM.",
            ));
        }
        (None, false) => {
            let base = ctx.quantity("takeoff_elevation")?.map_or(0.0, |q| q.to(m));
            let mut best: Option<(f64, Option<f64>)> = None;
            for (i, row) in profile.iter().enumerate() {
                let e = ctx
                    .row_quantity("terrain_profile", i, row, "elevation")?
                    .expect("required")
                    .to(m);
                let d = ctx
                    .row_quantity("terrain_profile", i, row, "distance")?
                    .map(|q| q.to(m));
                if best.is_none_or(|(b, _)| e > b) {
                    best = Some((e, d));
                }
            }
            let (e, d) = best.expect("a profile has a row");
            (e - base, Some(d))
        }
    };
    if h <= 0.0 {
        return Err(ToolError::invalid(
            "/height",
            "The flight height must be above the takeoff point.",
        ));
    }
    if t >= h {
        return Err(ToolError::invalid(
            if at.is_some() {
                "/terrain_profile"
            } else {
                "/highest_terrain"
            },
            "The ground reaches the flight height: the drone would hit it. Fly higher, or plan this area separately.",
        ));
    }
    let front = ctx.number("front_overlap")?.expect("required") / 100.0;
    let side = ctx.number("side_overlap")?.map(|s| s / 100.0);
    let hag = h - t;
    // Spacing is fixed by the flat plan; the footprint shrinks by hag / h.
    let worst = |o: f64| 1.0 - (1.0 - o) * h / hag;
    let fw = worst(front);
    let sw = side.map(worst);
    let target = ctx.number("target_overlap")?.map(|v| v / 100.0);
    let mut short = Vec::new();
    for (name, planned, got) in [("front", Some(front), Some(fw)), ("side", side, sw)] {
        let (Some(p), Some(g)) = (planned, got) else {
            continue;
        };
        let tgt = target.unwrap_or(p);
        if g < tgt {
            short.push(format!(
                "{name} overlap falls to {:.1}% over the highest ground, under {:.0}%",
                g * 100.0,
                tgt * 100.0
            ));
        }
    }
    if !short.is_empty() {
        let joined = short.join("; ");
        ctx.warnings.push(Warning::new(
            "OVERLAP_BELOW_TARGET",
            format!(
                "{}{}{}",
                joined[..1].to_uppercase(),
                &joined[1..],
                if fw < 0.0 || sw.is_some_and(|s| s < 0.0) {
                    ", leaving gaps."
                } else {
                    "."
                }
            ),
        ));
    }
    // Replanning the spacing at a new height H keeps overlap at the terrain
    // at 1 − (1 − o)·H/(H − t) ≥ m exactly when H ≥ t(1 − m)/(o − m).
    let min_h = match target {
        Some(mn) if t > 0.0 && [Some(front), side].into_iter().flatten().all(|o| mn < o) => {
            [Some(front), side]
                .into_iter()
                .flatten()
                .map(|o| t * (1.0 - mn) / (o - mn))
                .reduce(f64::max)
        }
        _ => None,
    };
    let q = |v: f64| Q { value: v, unit: m };
    let mut out = vec![
        ("effective_height", ctx.emit("effective_height", q(hag), m)),
        ("front_overlap_worst", Json::Num(fw * 100.0)),
    ];
    if let Some(s) = sw {
        out.push(("side_overlap_worst", Json::Num(s * 100.0)));
    }
    let cam = (
        ctx.quantity("sensor_width")?,
        ctx.quantity("focal_length")?,
        ctx.number("image_width")?,
    );
    if let (Some(s), Some(f), Some(iw)) = cam {
        let (s, f) = (s.to(m), f.to(m));
        if s <= 0.0 || f <= 0.0 {
            return Err(ToolError::invalid(
                "/sensor_width",
                "Sensor size and focal length must be positive.",
            ));
        }
        let cm = unit(QT::Length, "cm");
        out.push(("gsd_worst", ctx.emit("gsd_worst", q(s / iw * hag / f), cm)));
        out.push((
            "gsd_takeoff",
            ctx.emit("gsd_takeoff", q(s / iw * h / f), cm),
        ));
    }
    if let Some(v) = min_h {
        out.push(("min_height", ctx.emit("min_height", q(v), m)));
    }
    if let Some(d) = at {
        out.push((
            "highest_terrain_used",
            ctx.emit("highest_terrain_used", q(t), m),
        ));
        if let Some(d) = d {
            out.push(("highest_at", ctx.emit("highest_at", q(d), m)));
        }
    }
    Ok(Json::obj(out))
}
