//! The national height tools (add-international-grids, design: the
//! `geodesy.height` group): a GNSS ellipsoidal height to a national height
//! and back, by the geoid or quasi-geoid grid the issuer publishes, H = h − N.
//! Each tool is one `HeightGrid` and its own manifest; the arithmetic, the
//! grid reading and the explanation are here once. The interpolation is in
//! gp_geo::vgrid.

use gp_base::ErrorCode;
use gp_base::error::ToolError;
use gp_base::json::Json;
use gp_base::tool::{Ctx, Precision, Q};
use gp_base::units::{self, Quantity as QT};
use gp_geo::point;
use gp_geo::vgrid::Grid;

/// One national height grid and the words its answers use.
pub struct HeightGrid {
    pub asset: &'static str,
    pub version: &'static str,
    pub file: &'static str,
    /// The grid's name, as in "The SAGEOID2010 grid could not be read".
    pub name: &'static str,
    /// The surface the grid models: "geoid", or "quasi-geoid" for a
    /// normal-height system.
    pub surface: &'static str,
    /// The national height, as in "The Land Levelling Datum height".
    pub height: &'static str,
    /// The node spacing, as in "the four 2.5' nodes".
    pub spacing: &'static str,
    pub outside: &'static str,
    pub notice: &'static str,
    pub accuracy: &'static str,
}

fn m(value: f64) -> Q {
    Q {
        value,
        unit: units::by_symbol(QT::Length, "m").expect("registered unit"),
    }
}

/// Reads `lat`, `lon`, `height` and `from`, and answers with `converted`,
/// `ellipsoidal`, `orthometric`, `geoid_height` and `notice`.
pub fn run(ctx: &mut Ctx, g: &HeightGrid) -> Result<Json, ToolError> {
    let (lat, lon) = point::read(ctx, "lat", "lon")?;
    let height = ctx
        .req_quantity("height")?
        .to(units::by_symbol(QT::Length, "m").expect("registered unit"));
    let from_ellipsoidal = ctx.choice("from")? != Some("orthometric");
    let bytes = ctx.asset(g.asset, g.version, g.file)?;
    let grid = Grid::parse(&bytes).map_err(|e| {
        ToolError::new(
            ErrorCode::AssetIntegrity,
            format!("The {} grid could not be read: {e}.", g.name),
        )
    })?;
    // Longitudes are read into [-180°, 180°), so a grid that reaches 180°
    // (NZGeoid2016) would miss its own east edge, read as -180°. The meridian
    // is the same either way, and PROJ's vgridshift answers both, so a point
    // off the grid is tried again a turn east and a turn west.
    let n = [lon, lon + 360.0, lon - 360.0]
        .into_iter()
        .find_map(|l| grid.at(lat, l))
        .ok_or_else(|| ToolError::new(ErrorCode::OutOfDomain, g.outside).at("/lat"))?;
    let (h, big_h) = if from_ellipsoidal {
        (height, height - n)
    } else {
        (height + n, height)
    };
    let converted = if from_ellipsoidal { big_h } else { h };
    ctx.accuracy = Some(g.accuracy.into());
    if ctx.explaining() {
        ctx.step(
            format!("The {} height", g.surface),
            format!(
                "bilinear between the four {} nodes of {} around the point",
                g.spacing, g.name
            ),
            format!("{lat:.9}°, {lon:.9}°"),
            format!("N {n:.4} m"),
        );
        ctx.step(
            if from_ellipsoidal {
                format!("The {} height", g.height)
            } else {
                "The ellipsoidal height".to_string()
            },
            if from_ellipsoidal {
                "H = h − N"
            } else {
                "h = H + N"
            },
            if from_ellipsoidal {
                format!("{height:.4} m − {n:.4} m")
            } else {
                format!("{height:.4} m + {n:.4} m")
            },
            format!(
                "{} m",
                gp_base::display::number(converted, Precision::Decimals(3), ctx.options.format)
            ),
        );
    }
    Ok(Json::obj([
        ("converted", ctx.out("converted", m(converted))),
        ("ellipsoidal", ctx.out("ellipsoidal", m(h))),
        ("orthometric", ctx.out("orthometric", m(big_h))),
        ("geoid_height", ctx.out("geoid_height", m(n))),
        ("notice", Json::str(g.notice)),
    ]))
}
