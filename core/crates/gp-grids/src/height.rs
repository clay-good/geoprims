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

/// A grid served as whole-degree tiles (tools/data/height-tiles-assets.mjs),
/// `degrees` on a side and aligned to multiples of it, each named for its
/// south-west corner, like `s30e150.grid`. `names` lists the tiles there are;
/// a square without one has no value.
pub struct Tiles {
    pub degrees: f64,
    pub names: &'static [&'static str],
}

impl Tiles {
    /// The file of the tile holding a point. A point on a tile edge is in
    /// both tiles, which share their edge nodes, so either one answers the
    /// same; the first one there is is taken.
    fn file(&self, lat: f64, lon: f64) -> Option<String> {
        let d = self.degrees;
        let corners = |v: f64| {
            let low = (v / d).floor() * d;
            if v == low { [low, low - d] } else { [low, low] }
        };
        let name = |s: f64, w: f64| {
            format!(
                "{}{:02}{}{:03}",
                if s < 0.0 { 's' } else { 'n' },
                s.abs() as u32,
                if w < 0.0 { 'w' } else { 'e' },
                w.abs() as u32
            )
        };
        corners(lat).into_iter().find_map(|s| {
            corners(lon).into_iter().find_map(|w| {
                let n = name(s, w);
                self.names
                    .contains(&n.as_str())
                    .then(|| format!("{n}.grid"))
            })
        })
    }
}

/// One national height grid and the words its answers use.
pub struct HeightGrid {
    pub asset: &'static str,
    pub version: &'static str,
    /// The package, or with `tiles`, unused.
    pub file: &'static str,
    pub tiles: Option<&'static Tiles>,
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
    // Longitudes are read into [-180°, 180°), so a grid that reaches 180°
    // (NZGeoid2016) would miss its own east edge, read as -180°. The meridian
    // is the same either way, and PROJ's vgridshift answers both, so a point
    // off the grid is tried again a turn east and a turn west.
    let mut n = None;
    for l in [lon, lon + 360.0, lon - 360.0] {
        let file = match g.tiles {
            None => g.file.to_string(),
            Some(t) => match t.file(lat, l) {
                Some(f) => f,
                None => continue,
            },
        };
        let bytes = ctx.asset(g.asset, g.version, &file)?;
        let grid = Grid::parse(&bytes).map_err(|e| {
            ToolError::new(
                ErrorCode::AssetIntegrity,
                format!("The {} grid could not be read: {e}.", g.name),
            )
        })?;
        n = grid.at(lat, l);
        if n.is_some() {
            break;
        }
    }
    let n = n.ok_or_else(|| ToolError::new(ErrorCode::OutOfDomain, g.outside).at("/lat"))?;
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
