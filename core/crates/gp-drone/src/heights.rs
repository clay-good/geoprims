//! Typed heights (add-drone-suite, drone/mission-patterns, "Altitude
//! references on every waypoint"): sea-level heights become ellipsoidal ones
//! by the EGM96 geoid, through the same grid and interpolation the geodesy
//! height tools use (`gp_geo::geoid`).

use gp_base::ErrorCode;
use gp_base::error::ToolError;
use gp_base::tool::{Ctx, Reference};
use gp_geo::geoid::Grid;

pub(crate) const EGM96_ID: &str = "egm96-15";
const EGM96_VERSION: &str = "2009-08-29";
const EGM96_FILE: &str = "egm96-15.pgm";

pub(crate) const EGM96_REF: Reference = Reference {
    title: "The Development of the Joint NASA GSFC and NIMA Geopotential Model EGM96, NASA/TP-1998-206861",
    issuer: "Lemoine, F. G., et al., NASA Goddard Space Flight Center",
    year: 1998,
    edition: "NASA/TP-1998-206861",
    locator: "Geoid undulations relative to WGS 84",
    url: "https://ntrs.nasa.gov/citations/19980218814",
};

/// EGM96 geoid heights N (m) at each point (degrees), by the 12-point cubic
/// on the 15′ grid, and the grid's stated maximum cubic interpolation error.
pub(crate) fn egm96(ctx: &mut Ctx, points: &[(f64, f64)]) -> Result<(Vec<f64>, f64), ToolError> {
    let bytes = ctx.asset(EGM96_ID, EGM96_VERSION, EGM96_FILE)?;
    let grid = Grid::parse(&bytes).map_err(|e| {
        ToolError::new(
            ErrorCode::AssetIntegrity,
            format!("The EGM96 grid could not be read: {e}."),
        )
    })?;
    let n = points
        .iter()
        .map(|&(lat, lon)| grid.height(lat, lon, true))
        .collect();
    Ok((n, grid.max_cubic_error.unwrap_or(f64::NAN)))
}
