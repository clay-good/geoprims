//! NAD83(CSRS) between coordinate epochs by NRCan's Canadian velocity grid
//! v7 (add-international-grids, geodesy/national-grids, "NAD83(CSRS) epoch
//! propagation by the NRCan v7 velocity grid").
//!
//! NAD83(CSRS) is fixed to the North American plate, but Canada still moves
//! within it, mostly by post-glacial rebound: up to a few centimetres a year.
//! NRCan publishes that motion as north, east and up velocities in
//! millimetres a year at the nodes of a 0.25° grid. EPSG method 1114
//! (Geographic3D offset using NEU velocity grid) carries a position between
//! epochs with it: the velocities read at the point, the north and east ones
//! turned into rates of latitude and longitude by the ellipsoid's radii of
//! curvature at the point's height, and all three multiplied by the years
//! between the epochs. The grid is read at the position given, in either
//! direction; EPSG notes iteration is possible in reverse but not needed in
//! practice.

use crate::ellipsoid::Ellipsoid;
use crate::vgrid::Grid;

/// GRS 80, which NAD83(CSRS) is defined on.
pub fn grs80() -> Ellipsoid {
    crate::beta2007::grs80()
}

/// The three velocity grids, east, north and up, in millimetres per year.
pub struct Grids<'a> {
    pub east: Grid<'a>,
    pub north: Grid<'a>,
    pub up: Grid<'a>,
}

impl Grids<'_> {
    /// North, east and up velocities in mm/yr at a position in degrees,
    /// interpolated bilinearly as PROJ does (NRCan's own tools interpolate
    /// biquadratically), or `None` outside the grid.
    pub fn at(&self, lat: f64, lon: f64) -> Option<[f64; 3]> {
        Some([
            self.north.at(lat, lon)?,
            self.east.at(lat, lon)?,
            self.up.at(lat, lon)?,
        ])
    }
}

/// One propagation: the point at the target epoch (degrees and metres), the
/// north, east and up velocities read (mm/yr), and the rates of latitude and
/// longitude they give (radians per year).
pub struct Step {
    pub point: (f64, f64, f64),
    pub v: [f64; 3],
    pub rates: (f64, f64),
}

/// A NAD83(CSRS) position at epoch `t1` carried to epoch `t2`, both decimal
/// years. `None` outside the grid.
pub fn propagate(g: &Grids, lat: f64, lon: f64, h: f64, t1: f64, t2: f64) -> Option<Step> {
    Some(apply(g.at(lat, lon)?, lat, lon, h, t1, t2))
}

/// The propagation with the north, east and up velocities (mm/yr) given.
pub fn apply(v: [f64; 3], lat: f64, lon: f64, h: f64, t1: f64, t2: f64) -> Step {
    let ell = grs80();
    let phi = lat.to_radians();
    let rho = ell.meridional_radius(phi);
    let nu = ell.prime_vertical_radius(phi);
    // EPSG 1114: V_phi = V_N / (rho + h), V_lambda = V_E / ((nu + h) cos phi),
    // V_h = V_U, with the velocities in metres per year.
    let vphi = v[0] / 1000.0 / (rho + h);
    let vlam = v[1] / 1000.0 / ((nu + h) * phi.cos());
    let dt = t2 - t1;
    Step {
        point: (
            (phi + dt * vphi).to_degrees(),
            (lon.to_radians() + dt * vlam).to_degrees(),
            h + dt * v[2] / 1000.0,
        ),
        v,
        rates: (vphi, vlam),
    }
}
