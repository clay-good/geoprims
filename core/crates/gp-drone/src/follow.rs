//! Terrain following (add-drone-suite, drone/mission-patterns, "Altitude
//! references on every waypoint"): a set height over the ground becomes a
//! typed height at every waypoint, from the ground elevations a DEM gives
//! there, plus a clearance margin. Heights are written above sea level, above
//! the takeoff point, or above the ellipsoid (EGM96, as the geodesy height
//! tools use it), and every result names the DEM and its accuracy.

use gp_base::ErrorCode;
use gp_base::display;
use gp_base::error::ToolError;
use gp_base::json::Json;
use gp_base::tool::{
    Assumption, Ctx, Example, Field, Kind, Layer, Precision, Q, Reference, Related, ToolDef,
};
use gp_base::units::Quantity as QT;

use crate::{heights, unit};

const COPERNICUS_DEM: Reference = Reference {
    title: "Copernicus DEM Product Handbook",
    issuer: "ESA and European Commission (Copernicus DEM GLO-30)",
    year: 2024,
    edition: "GLO-30 release 2024_1",
    locator: "Product Handbook version 5.0: sections on the surface model (it includes buildings and vegetation) and absolute vertical accuracy",
    url: "https://dataspace.copernicus.eu/explore-data/data-collections/copernicus-contributing-missions/collections-description/COP-DEM",
};
const MISSION_PATTERNS_SPEC: Reference = Reference {
    title: "GeoPrims mission-patterns specification",
    issuer: "GeoPrims",
    year: 2026,
    edition: "repository specification, accessed 2026-12-14",
    locator: "Altitude references on every waypoint: terrain-following acknowledgment and the 15 m clearance margin",
    url: "https://github.com/clay-good/geoprims/blob/main/openspec/changes/add-drone-suite/specs/drone/mission-patterns/spec.md",
};

const fn len(name: &'static str, title: &'static str, help: &'static str) -> Field {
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
const fn deg(name: &'static str, title: &'static str, help: &'static str) -> Field {
    Field::new(
        name,
        title,
        help,
        Kind::Quantity {
            q: QT::Angle,
            unit: "deg",
        },
    )
}

const IN_ROW: &[Field] = &[
    deg("lat", "Latitude", "Decimal degrees, like 39.7392").required(),
    deg("lon", "Longitude", "Decimal degrees, like -105.0").required(),
    len(
        "ground",
        "Ground elevation",
        "Above sea level, read from your DEM at the waypoint, like 1,640 m",
    )
    .required(),
];
const OUT_ROW: &[Field] = &[
    deg("lat", "Latitude", "Degrees").precision(Precision::Decimals(7)),
    deg("lon", "Longitude", "Degrees").precision(Precision::Decimals(7)),
    len("ground", "Ground", "Above sea level, from the DEM").precision(Precision::Decimals(1)),
    len("height", "Height", "In the reference named beside it").precision(Precision::Decimals(1)),
    Field::new(
        "reference",
        "Reference",
        "msl, takeoff, or hae, as the export tool names it",
        Kind::Text { max_len: 8 },
    ),
];

pub static TERRAIN_FOLLOWING: ToolDef = ToolDef {
    id: "drone.mission.terrain-following",
    version: "1.0.1",
    title: "Terrain-following waypoint heights",
    summary: "Waypoint heights that hold a set height over the ground: the ground elevation from your DEM at each waypoint, plus the height and a clearance margin, written above sea level, above takeoff, or above the ellipsoid.",
    aliases: &[
        "terrain following calculator",
        "terrain follow waypoints",
        "AGL to MSL waypoints",
        "constant height above ground mission",
    ],
    keywords: &[
        "terrain following",
        "terrain",
        "DEM",
        "AGL",
        "MSL",
        "HAE",
        "waypoints",
        "clearance",
        "GLO-30",
    ],
    inputs: &[
        Field::new(
            "waypoints",
            "Waypoints",
            "In flight order, one per line: lat, lon, ground elevation from your DEM, like 39.7392, -105.0, 1640 m",
            Kind::List {
                items: IN_ROW,
                min: 1,
                max: 10_000,
            },
        )
        .required()
        .core(),
        len(
            "height_agl",
            "Height over the ground",
            "Above the DEM surface, like 80 m",
        )
        .required()
        .core(),
        Field::new(
            "dem_name",
            "DEM",
            "Where the ground elevations came from, like Copernicus GLO-30",
            Kind::Text { max_len: 80 },
        )
        .required()
        .core(),
        len(
            "dem_accuracy",
            "DEM vertical accuracy",
            "As its maker states it, like 4 m",
        )
        .required()
        .core(),
        Field::new(
            "surface_model_acknowledged",
            "Surface-model notice",
            "yes: a DEM counts trees, buildings, and towers unevenly or not at all, so the margin is all that clears them",
            Kind::Choice(&["yes"]),
        )
        .required()
        .core(),
        len(
            "clearance_margin",
            "Clearance margin",
            "Added to every waypoint, like 15 m (the default)",
        ),
        Field::new(
            "output_reference",
            "Write heights",
            "msl (above sea level, the default), takeoff (above the takeoff point), or hae (above the WGS 84 ellipsoid, by EGM96)",
            Kind::Choice(&["msl", "takeoff", "hae"]),
        ),
        len(
            "takeoff_elevation",
            "Takeoff elevation",
            "Above sea level, from -500 to 9,000 m, like 1,600 m; needed to write heights above takeoff",
        ),
    ],
    outputs: &[
        len(
            "highest",
            "Highest waypoint",
            "In the reference you chose",
        )
        .precision(Precision::Decimals(1)),
        len("lowest", "Lowest waypoint", "In the reference you chose")
            .precision(Precision::Decimals(1)),
        Field::new(
            "reference",
            "Heights are",
            "What every height is measured from",
            Kind::Text { max_len: 80 },
        ),
        len(
            "clearance_margin",
            "Clearance margin added",
            "To every waypoint",
        )
        .precision(Precision::Decimals(1)),
        Field::new(
            "dem",
            "DEM",
            "The ground elevations' source and stated accuracy",
            Kind::Text { max_len: 200 },
        ),
        Field::new(
            "waypoints",
            "Waypoints",
            "Each with its ground and its typed height",
            Kind::List {
                items: OUT_ROW,
                min: 1,
                max: 10_000,
            },
        ),
    ],
    errors: &[ErrorCode::InvalidInput],
    warnings: &["EXPERIMENTAL_TOOL", "INPUT_NORMALIZED"],
    model: "Height at each waypoint = ground elevation from the DEM + height over the ground + clearance margin, above sea level. Above takeoff, subtract the takeoff elevation; above the ellipsoid, add the EGM96 geoid height N at the waypoint (h = H + N, 15′ grid, cubic)",
    accuracy: "Exact arithmetic on the ground elevations you enter. The heights carry the DEM's own error, which you state, and between waypoints the ground is not checked at all. EGM96 is interpolated within 0.17 m of the model, which itself is good to about 0.5-1 m.",
    when_to_use: "Use this when a mapping or inspection flight should hold one height over hilly ground instead of one height over the takeoff point. Read the ground elevation at each waypoint from a DEM, and it returns each waypoint's height above sea level, above takeoff, or above the ellipsoid, with a clearance margin added, ready for the export tool.",
    limitations: "It does not read a DEM for you: you enter the ground elevation at each waypoint. A surface model such as GLO-30 includes trees and buildings unevenly, and a bare-earth model leaves them out, so the clearance margin is all that clears them. The ground between waypoints is not checked, so add waypoints where the ground rises between them. Sea-level heights are on the DEM's own vertical datum (EGM2008 for GLO-30), and the ellipsoid heights use EGM96.",
    references: &[COPERNICUS_DEM, heights::EGM96_REF, MISSION_PATTERNS_SPEC],
    examples: &[
        Example {
            id: "primary",
            title: "80 m over a ridge with GLO-30 ground heights, 15 m margin",
            input: r#"{"waypoints":[{"lat":39.74,"lon":-105.25,"ground":"1810 m"},{"lat":39.74,"lon":-105.245,"ground":"1862 m"},{"lat":39.74,"lon":-105.24,"ground":"1905 m"},{"lat":39.74,"lon":-105.235,"ground":"1871 m"}],"height_agl":"80 m","dem_name":"Copernicus GLO-30","dem_accuracy":"4 m","surface_model_acknowledged":"yes"}"#,
            source: "add-drone-suite terrain-following scenario: MSL = DEM + 80 m + the 15 m default margin",
        },
        Example {
            id: "hae",
            title: "The same ridge as ellipsoid heights for a GPS autopilot",
            input: r#"{"waypoints":[{"lat":39.74,"lon":-105.25,"ground":"1810 m"},{"lat":39.74,"lon":-105.245,"ground":"1862 m"},{"lat":39.74,"lon":-105.24,"ground":"1905 m"},{"lat":39.74,"lon":-105.235,"ground":"1871 m"}],"height_agl":"80 m","dem_name":"Copernicus GLO-30","dem_accuracy":"4 m","surface_model_acknowledged":"yes","output_reference":"hae"}"#,
            source: "EGM96 N at each waypoint from GeographicLib GeoidEval (egm96-15, cubic)",
        },
    ],
    primary_example: "primary",
    assets: &[heights::EGM96_ID],
    visualization: &[Layer {
        kind: "line-geodesic",
        map: &[("path", "waypoints")],
    }],
    related: &[
        Related {
            id: "drone.mission.export",
            reason: "next",
        },
        Related {
            id: "drone.mission.survey-grid",
            reason: "parent",
        },
        Related {
            id: "drone.photogrammetry.terrain-overlap",
            reason: "alternative",
        },
        Related {
            id: "geodesy.geoid.geoid-height",
            reason: "next",
        },
    ],
    assumptions: &[Assumption {
        name: "Default terrain-following clearance margin (product choice)",
        value: "15",
        unit: "m",
        source: "geoprims-mission-patterns-spec",
    }],
    sentence: "Waypoint heights run from {lowest} to {highest}, {reference}.",
    limits: &[("batchRows", 20)],
    run: run_terrain_following,
    ..ToolDef::BLANK
};

fn run_terrain_following(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let (d, m) = (unit(QT::Angle, "deg"), unit(QT::Length, "m"));
    if ctx.choice("surface_model_acknowledged")? != Some("yes") {
        return Err(ToolError::invalid(
            "/surface_model_acknowledged",
            "Set the surface-model notice to yes first: a DEM counts trees, buildings, and towers unevenly or not at all, so only the clearance margin clears them.",
        ));
    }
    let agl = ctx.req_quantity("height_agl")?.to(m);
    if !(0.0..=1_000.0).contains(&agl) {
        return Err(ToolError::invalid(
            "/height_agl",
            "Give a height over the ground from 0 to 1,000 m.",
        ));
    }
    let margin = ctx.quantity("clearance_margin")?.map_or(15.0, |q| q.to(m));
    if !(0.0..=500.0).contains(&margin) {
        return Err(ToolError::invalid(
            "/clearance_margin",
            "Give a clearance margin from 0 to 500 m.",
        ));
    }
    let acc = ctx.req_quantity("dem_accuracy")?.to(m);
    if !(0.0..=1_000.0).contains(&acc) {
        return Err(ToolError::invalid(
            "/dem_accuracy",
            "Give the DEM's vertical accuracy from 0 to 1,000 m, like 4 m.",
        ));
    }
    let name = ctx.text("dem_name")?.unwrap_or_default();
    let name = name.trim().to_owned();
    if name.is_empty() {
        return Err(ToolError::invalid(
            "/dem_name",
            "Name the DEM the ground elevations came from, like Copernicus GLO-30.",
        ));
    }
    let rows = ctx.rows("waypoints")?;
    let mut pts = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let lat = ctx
            .row_quantity("waypoints", i, row, "lat")?
            .expect("required")
            .to(d);
        let lon = ctx
            .row_quantity("waypoints", i, row, "lon")?
            .expect("required")
            .to(d);
        let ground = ctx
            .row_quantity("waypoints", i, row, "ground")?
            .expect("required")
            .to(m);
        if !(-90.0..=90.0).contains(&lat) {
            return Err(ToolError::invalid(
                &format!("/waypoints/{i}/lat"),
                "Latitude must be between -90° and 90°.",
            ));
        }
        if !(-500.0..=9_000.0).contains(&ground) {
            return Err(ToolError::invalid(
                &format!("/waypoints/{i}/ground"),
                "A ground elevation must be from -500 to 9,000 m above sea level.",
            ));
        }
        let (lon, w) = gp_base::angle::accept_lon(lon, &format!("/waypoints/{i}/lon"))?;
        ctx.warnings.extend(w);
        pts.push((lat, lon, ground));
    }
    let fmt = ctx.options.format;
    let num = move |x: f64, p: u8| display::number(x, Precision::Decimals(p), fmt);
    let reference = ctx.choice("output_reference")?.unwrap_or("msl");
    let (offsets, words, extra) = match reference {
        "takeoff" => {
            let Some(t) = ctx.quantity("takeoff_elevation")? else {
                return Err(ToolError::invalid(
                    "/takeoff_elevation",
                    "Give the takeoff elevation above sea level to write heights above takeoff, like 1,600 m.",
                ));
            };
            let t = t.to(m);
            if !(-500.0..=9_000.0).contains(&t) {
                return Err(ToolError::invalid(
                    "/takeoff_elevation",
                    "A takeoff elevation must be from -500 to 9,000 m above sea level, like 1,600 m.",
                ));
            }
            (
                vec![-t; pts.len()],
                format!("above the takeoff point at {} m", num(t, 1)),
                String::new(),
            )
        }
        "hae" => {
            let ll: Vec<(f64, f64)> = pts.iter().map(|&(la, lo, _)| (la, lo)).collect();
            let (n, err) = heights::egm96(ctx, &ll)?;
            (
                n,
                "above the WGS 84 ellipsoid".to_owned(),
                format!(
                    "; EGM96 geoid heights interpolated within {} m",
                    num(err, 3)
                ),
            )
        }
        _ => (
            vec![0.0; pts.len()],
            "above sea level".to_owned(),
            String::new(),
        ),
    };
    let mj = |v: f64| Q { value: v, unit: m }.to_json();
    let dj = |v: f64| Q { value: v, unit: d }.to_json();
    let mut out_rows = Vec::with_capacity(pts.len());
    let (mut hi, mut lo) = (f64::NEG_INFINITY, f64::INFINITY);
    let mut hi_ground = 0.0;
    let mut hi_off = 0.0;
    for (&(la, lon, g), &off) in pts.iter().zip(&offsets) {
        let h = g + agl + margin + off;
        if h > hi {
            (hi, hi_ground, hi_off) = (h, g, off);
        }
        lo = lo.min(h);
        out_rows.push(Json::obj([
            ("lat", dj(la)),
            ("lon", dj(lon)),
            ("ground", mj(g)),
            ("height", mj(h)),
            ("reference", Json::str(reference)),
        ]));
    }
    if ctx.explaining() {
        ctx.step(
            "Height over the DEM",
            "height over the ground + clearance margin",
            format!("{} m + {} m", num(agl, 1), num(margin, 1)),
            format!("{} m", num(agl + margin, 1)),
        );
        let (formula, sub) = match reference {
            "takeoff" => (
                "ground + height + margin − takeoff elevation",
                format!(
                    "{} m + {} m − {} m",
                    num(hi_ground, 1),
                    num(agl + margin, 1),
                    num(-hi_off, 1)
                ),
            ),
            "hae" => (
                "ground + height + margin + EGM96 N",
                format!(
                    "{} m + {} m + ({} m)",
                    num(hi_ground, 1),
                    num(agl + margin, 1),
                    num(hi_off, 3)
                ),
            ),
            _ => (
                "ground + height + margin",
                format!("{} m + {} m", num(hi_ground, 1), num(agl + margin, 1)),
            ),
        };
        ctx.step(
            "Highest waypoint",
            formula,
            sub,
            format!("{} m", num(hi, 1)),
        );
    }
    let dem = format!("{name}, stated vertical accuracy {} m{extra}", num(acc, 1));
    Ok(Json::obj([
        ("highest", ctx.out("highest", Q { value: hi, unit: m })),
        ("lowest", ctx.out("lowest", Q { value: lo, unit: m })),
        ("reference", Json::str(words)),
        (
            "clearance_margin",
            ctx.out(
                "clearance_margin",
                Q {
                    value: margin,
                    unit: m,
                },
            ),
        ),
        ("dem", Json::str(dem)),
        ("waypoints", Json::Arr(out_rows)),
    ]))
}
