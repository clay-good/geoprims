//! NAD83(CSRS) between coordinate epochs by NRCan's Canadian velocity grid
//! v7 (add-international-grids, geodesy/national-grids, "NAD83(CSRS) epoch
//! propagation by the NRCan v7 velocity grid"). The math is in
//! gp_geo::csrs.

use gp_base::ErrorCode;
use gp_base::error::{ToolError, Warning};
use gp_base::json::Json;
use gp_base::tool::{Ctx, Example, Field, Kind, Layer, Precision, Q, Reference, Related, ToolDef};
use gp_base::units::{self, Quantity as QT};
use gp_geo::csrs::{self, Grids};
use gp_geo::point;
use gp_geo::vgrid::Grid;

pub const NAD83V70VG_ID: &str = "nad83v70vg";
pub const NAD83V70VG_VERSION: &str = "7.0";

const ACCURACY: &str = "The tool reads NRCan's grid bilinearly, as PROJ does, and agrees with PROJ 9.9.0 applying the same file within a micrometre at 5,000 random points across the grid carried from 1997.0 to 2010.0. It reproduces the result of EPSG's worked example for this method to the printed ten-thousandth of a second and millimetre, though the velocities EPSG prints are not quite this grid's (see the limitations). NRCan's own tools interpolate biquadratically, and over the grid the two readings differ by up to about 1 mm a year, measured.";
const FRAME: &str = "NAD83(CSRS) is fixed to the North American plate; its versions differ mainly in their reference epoch, 1997.0 for v2 and v3, 2002.0 for v4, and 2010.0 for v6, v7 and v8. A position is only complete with its epoch.";

const EPSG_1114: Reference = Reference {
    title: "EPSG coordinate operation method 1114, Geographic3D offset using NEU velocity grid (NTv2_Vel)",
    issuer: "IOGP, EPSG Geodetic Parameter Dataset",
    year: 2025,
    edition: "Revised 2025-08-19",
    locator: "The method's formula, the north and east velocities to rates of latitude and longitude by the meridian and prime-vertical radii at the point's height, the up velocity as is, all multiplied by the years between the epochs; and its example, a point in Manitoba from NAD83(CSRS)v6 at 2010.0 to v3 at 1997.0 and back",
    url: "https://epsg.org/coord-operation-method_1114/Geographic3D-Offset-using-NEU-velocity-grid-NTv2-Vel.html",
};

fn unit(q: QT, s: &str) -> &'static gp_base::units::Unit {
    units::by_symbol(q, s).expect("registered unit")
}
fn m(v: f64) -> Q {
    Q {
        value: v,
        unit: unit(QT::Length, "m"),
    }
}
fn deg(v: f64) -> Q {
    Q {
        value: v,
        unit: unit(QT::Angle, "deg"),
    }
}
const fn angle(name: &'static str, title: &'static str, help: &'static str) -> Field {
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
const fn length(name: &'static str, title: &'static str, help: &'static str) -> Field {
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

pub static NAD83CSRS_EPOCH: ToolDef = ToolDef {
    id: "geodesy.datum.nad83csrs-epoch",
    title: "NAD83(CSRS) between epochs by NRCan's velocity grid",
    summary: "Carries a Canadian NAD83(CSRS) latitude, longitude, and ellipsoidal height from one coordinate epoch to another, such as 1997.0 to 2010.0, by NRCan's Canadian velocity grid v7, for the slow motion of the ground within the plate.",
    aliases: &[
        "NAD83(CSRS) epoch",
        "NAD83 CSRS velocity grid",
        "CSRS epoch propagation",
        "NAD83(CSRS) 1997 to 2010",
        "Canadian velocity grid",
    ],
    keywords: &[
        "NAD83(CSRS)",
        "CSRS",
        "Canada",
        "NRCan",
        "epoch",
        "velocity",
        "rebound",
        "datum",
    ],
    inputs: &[
        angle("lat", "Latitude", "North positive, like 49.885915")
            .required()
            .core()
            .precision(Precision::Decimals(9))
            .angle_range("[-90,90]"),
        angle(
            "lon",
            "Longitude",
            "East positive, so west is negative, like -99.911405",
        )
        .required()
        .core()
        .precision(Precision::Decimals(9))
        .angle_range("[-180,180)"),
        length(
            "height",
            "Ellipsoidal height",
            "Above the GRS 80 ellipsoid, like 373.795 m",
        )
        .required()
        .core(),
        Field::new(
            "from_epoch",
            "From epoch",
            "The decimal year the position is at, like 2010.0",
            Kind::Number {
                min: 1990.0,
                max: 2050.0,
            },
        )
        .required()
        .core(),
        Field::new(
            "to_epoch",
            "To epoch",
            "The decimal year to carry it to, like 1997.0",
            Kind::Number {
                min: 1990.0,
                max: 2050.0,
            },
        )
        .required()
        .core(),
    ],
    outputs: &[
        angle("lat", "Latitude", "At the epoch carried to")
            .precision(Precision::Decimals(9))
            .angle_range("[-90,90]"),
        angle("lon", "Longitude", "At the epoch carried to")
            .precision(Precision::Decimals(9))
            .angle_range("[-180,180)"),
        length("height", "Ellipsoidal height", "At the epoch carried to")
            .precision(Precision::Decimals(4)),
        Field::new(
            "v_north",
            "North velocity",
            "From the grid, millimetres a year",
            Kind::Number {
                min: -100.0,
                max: 100.0,
            },
        )
        .precision(Precision::Decimals(3)),
        Field::new(
            "v_east",
            "East velocity",
            "From the grid, millimetres a year",
            Kind::Number {
                min: -100.0,
                max: 100.0,
            },
        )
        .precision(Precision::Decimals(3)),
        Field::new(
            "v_up",
            "Up velocity",
            "From the grid, millimetres a year",
            Kind::Number {
                min: -100.0,
                max: 100.0,
            },
        )
        .precision(Precision::Decimals(3)),
        length("shift", "How far it moved", "On the ground, horizontally")
            .precision(Precision::Decimals(4)),
        length(
            "height_change",
            "Height change",
            "What the years did to the ellipsoidal height",
        )
        .precision(Precision::Decimals(4)),
        Field::new(
            "frame",
            "Reference frame",
            "What the coordinates are taken to be",
            Kind::Text { max_len: 260 },
        ),
    ],
    errors: &[
        ErrorCode::InvalidInput,
        ErrorCode::OutOfDomain,
        ErrorCode::AssetIntegrity,
    ],
    warnings: &["REALIZATION_ASSUMED", "EXPERIMENTAL_TOOL"],
    model: "EPSG method 1114 with NRCan's Canadian velocity grid v7: the north, east and up velocities read bilinearly from the 0.25° grid at the position given; the north and east ones turned into rates of latitude and longitude, V_N/(ρ + h) and V_E/((ν + h) cos φ) with ρ and ν the GRS 80 meridian and prime-vertical radii; and all three multiplied by the years between the epochs and added",
    accuracy: ACCURACY,
    when_to_use: "Use this when two Canadian NAD83(CSRS) positions are at different epochs, such as a 1997.0 control point and a 2010.0 survey or a precise point positioning answer, and have to be compared; or to bring a coordinate to the epoch a provincial standard names. The motion is a few millimetres a year; around Hudson Bay the ground rises about a centimetre a year (9 mm at Churchill).",
    limitations: "This moves a position within NAD83(CSRS) between epochs; it does not move between NAD83(CSRS) and ITRF, WGS 84 or the original NAD83. The grid is read bilinearly, as PROJ does; NRCan's own tools read it biquadratically, and the two differ by up to about 1 mm a year where the velocities change fastest, which over the 13 years from 1997.0 to 2010.0 is about 13 mm. EPSG's worked example for this method prints velocities this grid does not give at its point (east 2.46 mm/yr where no node nearby exceeds 2.437); over its 13 years the difference is half a millimetre, below what it prints. NRCan's v8 grid is not in PROJ-data yet. The grid covers 142°W to 40°W and 41°N to 85°N.",
    references: &[EPSG_1114],
    examples: &[Example {
        id: "primary",
        title: "A point in Manitoba from 2010.0 to 1997.0",
        source: "EPSG coordinate operation method 1114 (revised 2025-08-19): 49°53'09.2927\"N 99°54'41.0572\"W, 373.795 m on NAD83(CSRS)v6 at 2010.0 taken to 1997.0; EPSG prints 49°53'09.2931\"N 99°54'41.0588\"W, 373.819 m, which the grid's own velocities reproduce to the precision printed",
        input: r#"{"lat":"49°53'09.2927\"N","lon":"99°54'41.0572\"W","height":"373.795 m","from_epoch":2010.0,"to_epoch":1997.0}"#,
    }],
    primary_example: "primary",
    assets: &[NAD83V70VG_ID],
    visualization: &[Layer {
        kind: "point",
        map: &[("lat", "lat"), ("lon", "lon")],
    }],
    related: &[
        Related {
            id: "geodesy.datum.plate-motion",
            reason: "alternative",
        },
        Related {
            id: "geodesy.utm.forward",
            reason: "next",
        },
        Related {
            id: "geodesy.height.convert",
            reason: "next",
        },
    ],
    sentence: "That is {lat}, {lon}, {height}, {shift} away on the ground.",
    limits: &[("batchRows", 10_000)],
    run: run_nad83csrs_epoch,
    ..ToolDef::BLANK
};

fn grid<'a>(bytes: &'a [u8], c: &str) -> Result<Grid<'a>, ToolError> {
    Grid::parse(bytes).map_err(|e| {
        ToolError::new(
            ErrorCode::AssetIntegrity,
            format!("NRCan's {c} velocity grid could not be read: {e}."),
        )
    })
}

fn epoch(ctx: &Ctx, name: &str) -> Result<f64, ToolError> {
    match ctx.number(name)? {
        Some(t) if t.is_finite() => Ok(t),
        _ => Err(ToolError::invalid(
            &format!("/{name}"),
            "The epoch is a decimal year, like 2010.0.",
        )),
    }
}

fn run_nad83csrs_epoch(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let (lat, lon) = point::read(ctx, "lat", "lon")?;
    let h = ctx.req_quantity("height")?.to(unit(QT::Length, "m"));
    if !h.is_finite() {
        return Err(ToolError::invalid(
            "/height",
            "The height is metres above the ellipsoid.",
        ));
    }
    let (t1, t2) = (epoch(ctx, "from_epoch")?, epoch(ctx, "to_epoch")?);
    let be = ctx.asset(NAD83V70VG_ID, NAD83V70VG_VERSION, "ve.grid")?;
    let bn = ctx.asset(NAD83V70VG_ID, NAD83V70VG_VERSION, "vn.grid")?;
    let bu = ctx.asset(NAD83V70VG_ID, NAD83V70VG_VERSION, "vu.grid")?;
    let g = Grids {
        east: grid(&be, "east")?,
        north: grid(&bn, "north")?,
        up: grid(&bu, "up")?,
    };
    let step = csrs::propagate(&g, lat, lon, h, t1, t2).ok_or_else(|| {
        ToolError::new(
            ErrorCode::OutOfDomain,
            "The point is outside NRCan's velocity grid, which covers 142°W to 40°W and 41°N to 85°N.",
        )
        .at("/lat")
    })?;
    let (lat2, lon2, h2) = step.point;
    let (north, east) = csrs::grs80().ground_offset(lat, lat2 - lat, lon2 - lon);
    let shift = north.hypot(east);
    ctx.warnings
        .push(Warning::new("REALIZATION_ASSUMED", FRAME));
    ctx.accuracy = Some(ACCURACY.into());
    ctx.context.push(("from_epoch", Json::Num(t1)));
    ctx.context.push(("to_epoch", Json::Num(t2)));
    if ctx.explaining() {
        let v = step.v;
        ctx.step(
            "The velocities",
            "bilinear between the four 0.25° nodes of NRCan's grid around the point",
            format!("{lat:.9}°, {lon:.9}°"),
            format!(
                "north {:.3}, east {:.3}, up {:.3} mm a year",
                v[0], v[1], v[2]
            ),
        );
        ctx.step(
            "As rates of latitude and longitude",
            "north over (ρ + h), east over ((ν + h) cos φ), on GRS 80",
            format!("north {:.3}, east {:.3} mm a year", v[0], v[1]),
            format!(
                "{:.8e} and {:.8e} radians a year",
                step.rates.0, step.rates.1
            ),
        );
        ctx.step(
            "Over the years between",
            "each rate times the years from the first epoch to the second",
            format!("{t1} to {t2}, {:.3} years", t2 - t1),
            format!(
                "{}°",
                gp_base::display::number(lat2, Precision::Decimals(9), ctx.options.format)
            ),
        );
    }
    Ok(Json::obj([
        ("lat", ctx.out("lat", deg(lat2))),
        ("lon", ctx.out("lon", deg(lon2))),
        ("height", ctx.out("height", m(h2))),
        ("v_north", Json::Num(step.v[0])),
        ("v_east", Json::Num(step.v[1])),
        ("v_up", Json::Num(step.v[2])),
        ("shift", ctx.out("shift", m(shift))),
        ("height_change", ctx.out("height_change", m(h2 - h))),
        ("frame", Json::str(FRAME)),
    ]))
}
