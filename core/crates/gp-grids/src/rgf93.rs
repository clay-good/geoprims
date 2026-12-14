//! NTF to RGF93 by IGN's grid of geocentric translations, gr3df97a
//! (add-international-grids, geodesy/national-grids, "RGF93 Lambert-93 with
//! the IGN grids"). The math is in gp_geo::ntf.

use gp_base::ErrorCode;
use gp_base::error::{ToolError, Warning};
use gp_base::json::Json;
use gp_base::tool::{Ctx, Example, Field, Kind, Layer, Precision, Q, Reference, Related, ToolDef};
use gp_base::units::{self, Quantity as QT};
use gp_geo::ntf::{self, Grids};
use gp_geo::point;
use gp_geo::vgrid::Grid;

pub const GR3DF97A_ID: &str = "gr3df97a";
pub const GR3DF97A_VERSION: &str = "1997";

const ACCURACY: &str = "The tool follows IGN's published steps and reproduces every intermediate of the worked example the EPSG registry prints for this method, from the four grid nodes to the result to a ten-thousandth of a second. At 5,000 random points across the grid it agrees with PROJ 9.9.0 applying the same file within 0.5 mm going to RGF93, where PROJ iterates and IGN's method makes one pass from its mean translation, and within a micrometre going to NTF, where the two compute the same thing. What the transformation itself is worth is a different question: EPSG records it (EPSG 9327) at 1 m.";
const FRAME: &str = "RGF93 is France's realization of ETRS89; its v1, v2 and v2b realizations differ by a few centimetres and share this grid. A satellite position on WGS 84 or ITRF is about half a metre from it today.";
const HEIGHT_NOTE: &str = "NTF has no ellipsoidal heights, so the height is taken as 0 unless you give one, and the height that comes out carries no meaning; IOGP says to drop it.";

const IOGP: Reference = Reference {
    title: "Coordinate Conversions and Transformations including Formulas, IOGP Publication 373-7-2 (Guidance Note 7-2)",
    issuer: "International Association of Oil & Gas Producers (IOGP)",
    year: 2019,
    edition: "Revised September 2019",
    locator: "Section 4.3.1.1, France geocentric interpolation (EPSG method 9655): IGN's steps from note NT/G 88, the mean translation of −168, −60 and +320 m to find the approximate RGF93 position, the grid read there, and the reverse read at the RGF93 point",
    url: "https://www.iogp.org/wp-content/uploads/2019/09/373-07-02.pdf",
};

const EPSG_1087: Reference = Reference {
    title: "EPSG coordinate operation method 1087, Geocentric translation by grid interpolation (IGN)",
    issuer: "IOGP, EPSG Geodetic Parameter Dataset",
    year: 2025,
    edition: "Revised 2025-08-19",
    locator: "The method's example: NTF 48°50'40.2441\"N 2°25'32.4187\"E, its approximate RGF93 position, the four grid nodes, the interpolated translation and the geocentric coordinates on both sides, to RGF93 48°50'40.0050\"N 2°25'29.8960\"E, and the same point in reverse",
    url: "https://epsg.org/coord-operation-method_1087/Geocentric-translation-by-Grid-Interpolation-IGN.html",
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

pub static RGF93: ToolDef = ToolDef {
    id: "geodesy.datum.rgf93",
    title: "NTF to RGF93 by IGN's grid",
    summary: "Moves a French latitude and longitude between NTF, the old datum of the Lambert zones, and RGF93, the modern one Lambert-93 is defined on, by IGN's grid of geocentric translations gr3df97a, either way.",
    aliases: &[
        "NTF to RGF93",
        "RGF93 to NTF",
        "NTF to WGS84",
        "French datum transformation",
        "gr3df97a",
    ],
    keywords: &[
        "NTF",
        "RGF93",
        "France",
        "IGN",
        "Lambert",
        "datum",
        "grid",
        "translation",
    ],
    inputs: &[
        angle("lat", "Latitude", "North positive, like 48.844512")
            .required()
            .core()
            .precision(Precision::Decimals(9))
            .angle_range("[-90,90]"),
        angle(
            "lon",
            "Longitude",
            "East of Greenwich, not Paris, like 2.425672",
        )
        .required()
        .core()
        .precision(Precision::Decimals(9))
        .angle_range("[-180,180)"),
        length(
            "height",
            "Ellipsoidal height",
            "Above the ellipsoid of the datum given, like 0 m; NTF has none, so leave it at 0 unless you know it",
        ),
        Field::new(
            "direction",
            "Direction",
            "to-rgf93 (the default) from an NTF position, or to-ntf, like to-rgf93",
            Kind::Choice(&["to-rgf93", "to-ntf"]),
        ),
    ],
    outputs: &[
        angle("lat", "Latitude", "On the datum moved to")
            .precision(Precision::Decimals(9))
            .angle_range("[-90,90]"),
        angle("lon", "Longitude", "On the datum moved to, east of Greenwich")
            .precision(Precision::Decimals(9))
            .angle_range("[-180,180)"),
        length(
            "height",
            "Ellipsoidal height",
            "Above the ellipsoid of the datum moved to; meaningless when the NTF height was assumed",
        )
        .precision(Precision::Decimals(3)),
        length("tx", "X translation", "The grid's tX, NTF to RGF93")
            .precision(Precision::Decimals(3)),
        length("ty", "Y translation", "The grid's tY, NTF to RGF93")
            .precision(Precision::Decimals(3)),
        length("tz", "Z translation", "The grid's tZ, NTF to RGF93")
            .precision(Precision::Decimals(3)),
        length(
            "shift",
            "How far it moved",
            "On the ground, horizontally",
        )
        .precision(Precision::Decimals(3)),
        angle(
            "azimuth",
            "Which way it moved",
            "Degrees from true north",
        )
        .precision(Precision::Decimals(1))
        .angle_range("[0,360)"),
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
    model: "IGN's method from note NT/G 88, as IOGP Guidance Note 7-2 section 4.3.1.1 gives it: the position to geocentric coordinates on its own ellipsoid (Clarke 1880 (IGN) for NTF, GRS 80 for RGF93); the translation read bilinearly from IGN's 0.1° grid gr3df97a, whose nodes are RGF93 positions, at the RGF93 point or, going from NTF, at the approximate RGF93 point IGN's mean translation of −168, −60 and +320 m gives; the translation added going to RGF93 or taken away going to NTF; and the result back to a latitude and longitude by Vermeille's closed form",
    accuracy: ACCURACY,
    when_to_use: "Use this when old French coordinates on NTF, from a Lambert I to IV or Lambert II étendu plan or an old survey, have to sit on RGF93 with Lambert-93 or a GNSS position, or the other way. Undo the NTF Lambert projection first, then this, then geodesy.projection.lambert93-forward for Lambert-93.",
    limitations: "Longitudes here are degrees east of Greenwich; NTF positions are often written in grads from the Paris meridian, which must be converted first (Paris is 2.337229° east of Greenwich). NTF has no ellipsoidal heights, so the height defaults to 0 m and the height out is not a real height; heights belong on IGN69 with geodesy.height.raf20. The grid covers 41°N to 52°N and 5.5°W to 10°E, mainland France and Corsica; there is no answer outside it. EPSG records the transformation at 1 m, and IGN's local grids can do better in some places. The NTF Lambert zones themselves are not projected here.",
    references: &[IOGP, EPSG_1087],
    examples: &[Example {
        id: "primary",
        title: "EPSG's worked example near Paris",
        source: "EPSG coordinate operation method 1087 (revised 2025-08-19): NTF 48°50'40.2441\"N 2°25'32.4187\"E with height 0 gives RGF93 48°50'40.0050\"N 2°25'29.8960\"E",
        input: r#"{"lat":"48°50'40.2441\"N","lon":"2°25'32.4187\"E"}"#,
    }],
    primary_example: "primary",
    assets: &[GR3DF97A_ID],
    visualization: &[Layer {
        kind: "point",
        map: &[("lat", "lat"), ("lon", "lon")],
    }],
    related: &[
        Related {
            id: "geodesy.projection.lambert93-forward",
            reason: "next",
        },
        Related {
            id: "geodesy.height.raf20",
            reason: "next",
        },
        Related {
            id: "geodesy.datum.etrf",
            reason: "next",
        },
    ],
    sentence: "That is {lat}, {lon}, {shift} away on the ground.",
    limits: &[("batchRows", 10_000)],
    run: run_rgf93,
    ..ToolDef::BLANK
};

fn grid<'a>(bytes: &'a [u8], axis: &str) -> Result<Grid<'a>, ToolError> {
    Grid::parse(bytes).map_err(|e| {
        ToolError::new(
            ErrorCode::AssetIntegrity,
            format!("IGN's gr3df97a {axis} grid could not be read: {e}."),
        )
    })
}

fn run_rgf93(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let (lat, lon) = point::read(ctx, "lat", "lon")?;
    let h = ctx
        .quantity("height")?
        .map_or(0.0, |q| q.to(unit(QT::Length, "m")));
    if !h.is_finite() {
        return Err(ToolError::invalid(
            "/height",
            "The height is metres above the ellipsoid.",
        ));
    }
    let to_ntf = ctx.choice("direction")? == Some("to-ntf");
    let bx = ctx.asset(GR3DF97A_ID, GR3DF97A_VERSION, "tx.grid")?;
    let by = ctx.asset(GR3DF97A_ID, GR3DF97A_VERSION, "ty.grid")?;
    let bz = ctx.asset(GR3DF97A_ID, GR3DF97A_VERSION, "tz.grid")?;
    let g = Grids {
        x: grid(&bx, "X")?,
        y: grid(&by, "Y")?,
        z: grid(&bz, "Z")?,
    };
    let step = ntf::transform(&g, lat, lon, h, to_ntf).ok_or_else(|| {
        ToolError::new(
            ErrorCode::OutOfDomain,
            "The point is outside IGN's grid, which covers 41°N to 52°N and 5.5°W to 10°E: mainland France and Corsica.",
        )
        .at("/lat")
    })?;
    let (lat2, lon2, h2) = step.point;
    let to = if to_ntf {
        ntf::clarke1880_ign()
    } else {
        ntf::grs80()
    };
    let (north, east) = to.ground_offset(lat, lat2 - lat, lon2 - lon);
    let shift = north.hypot(east);
    let az = if shift == 0.0 {
        0.0
    } else {
        east.atan2(north).to_degrees().rem_euclid(360.0)
    };
    ctx.warnings
        .push(Warning::new("REALIZATION_ASSUMED", FRAME));
    ctx.accuracy = Some(ACCURACY.into());
    ctx.context.push(("height_note", Json::str(HEIGHT_NOTE)));
    if ctx.explaining() {
        let xyz = |p: (f64, f64, f64)| format!("X {:.3} m, Y {:.3} m, Z {:.3} m", p.0, p.1, p.2);
        let t = step.t;
        ctx.step(
            "To geocentric coordinates",
            if to_ntf {
                "on GRS 80, the ellipsoid RGF93 uses"
            } else {
                "on Clarke 1880 (IGN), the ellipsoid NTF uses"
            },
            format!("{lat:.9}°, {lon:.9}°, {h:.3} m"),
            xyz(step.from),
        );
        ctx.step(
            "Where to read the grid",
            if to_ntf {
                "at the RGF93 point itself, since the grid's nodes are RGF93 positions"
            } else {
                "at the approximate RGF93 point IGN's mean translation of −168, −60 and +320 m gives"
            },
            xyz(step.from),
            format!("{:.8}°, {:.8}°", step.at.0, step.at.1),
        );
        ctx.step(
            "The translation",
            "bilinear between the four 0.1° nodes around that point",
            format!("{:.8}°, {:.8}°", step.at.0, step.at.1),
            format!("tX {:.3} m, tY {:.3} m, tZ {:.3} m", t[0], t[1], t[2]),
        );
        ctx.step(
            if to_ntf { "Taken away" } else { "Added" },
            if to_ntf {
                "RGF93 to NTF takes the translation away"
            } else {
                "NTF to RGF93 adds it"
            },
            xyz(step.from),
            xyz(step.to),
        );
        ctx.step(
            "Back to a latitude and longitude",
            if to_ntf {
                "on Clarke 1880 (IGN), by Vermeille's closed form"
            } else {
                "on GRS 80, by Vermeille's closed form"
            },
            xyz(step.to),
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
        ("tx", ctx.out("tx", m(step.t[0]))),
        ("ty", ctx.out("ty", m(step.t[1]))),
        ("tz", ctx.out("tz", m(step.t[2]))),
        ("shift", ctx.out("shift", m(shift))),
        ("azimuth", ctx.out("azimuth", deg(az))),
        ("frame", Json::str(FRAME)),
    ]))
}
