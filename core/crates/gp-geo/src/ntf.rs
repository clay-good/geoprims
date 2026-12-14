//! NTF to RGF93 and back by IGN's grid of geocentric translations, gr3df97a
//! (add-international-grids, geodesy/national-grids, "RGF93 Lambert-93 with
//! the IGN grids").
//!
//! IGN's method (its note NT/G 88, transcribed in IOGP Guidance Note 7-2
//! section 4.3.1.1, EPSG methods 9655 and 1087) is a geocentric translation
//! that varies across France: tX, tY and tZ at the nodes of a 0.1° grid,
//! interpolated bilinearly and added to the NTF geocentric coordinates on
//! Clarke 1880 (IGN) to give RGF93 geocentric coordinates on GRS 80. The
//! nodes are RGF93 positions. So the reverse interpolates at the RGF93 point
//! it starts from and takes the translation away, while the forward first
//! finds roughly where it is going, by IGN's mean translation for all of
//! France, and interpolates there.

use crate::ellipsoid::Ellipsoid;
use crate::frames;
use crate::vgrid::Grid;

/// IGN's mean translation from NTF to RGF93 for all of France, metres along
/// X, Y and Z (EPSG transformation 1651), which the forward uses only to find
/// where in the grid to interpolate.
pub const MEAN: [f64; 3] = [-168.0, -60.0, 320.0];

/// Clarke 1880 (IGN), which NTF is defined on (EPSG ellipsoid 7011).
pub fn clarke1880_ign() -> Ellipsoid {
    Ellipsoid {
        id: "clarke1880ign",
        name: "Clarke 1880 (IGN)",
        a: 6_378_249.2,
        f: 1.0 / 293.466_021_293_627,
    }
}

/// GRS 80, which RGF93 is defined on.
pub fn grs80() -> Ellipsoid {
    crate::beta2007::grs80()
}

/// The three translation grids, X, Y and Z, in metres.
pub struct Grids<'a> {
    pub x: Grid<'a>,
    pub y: Grid<'a>,
    pub z: Grid<'a>,
}

impl Grids<'_> {
    /// The translation at an RGF93 position in degrees, or `None` outside
    /// the grid.
    pub fn at(&self, lat: f64, lon: f64) -> Option<[f64; 3]> {
        Some([
            self.x.at(lat, lon)?,
            self.y.at(lat, lon)?,
            self.z.at(lat, lon)?,
        ])
    }
}

/// One run: the point reached (degrees and metres), the geocentric
/// coordinates on each side, the translation applied, and the RGF93 position
/// it was interpolated at -- for the forward, IGN's approximate one.
pub struct Step {
    pub point: (f64, f64, f64),
    pub from: (f64, f64, f64),
    pub to: (f64, f64, f64),
    pub t: [f64; 3],
    pub at: (f64, f64),
}

fn geographic(ell: &Ellipsoid, p: (f64, f64, f64)) -> Option<(f64, f64, f64)> {
    frames::from_ecef(ell, p.0, p.1, p.2)
        .map(|(phi, lam, h)| (phi.to_degrees(), lam.to_degrees(), h))
}

/// NTF to RGF93 (`to_ntf` false) or RGF93 to NTF: latitude and longitude in
/// degrees east of Greenwich, ellipsoidal height in metres. `None` when the
/// position the grid is read at is outside it.
pub fn transform(g: &Grids, lat: f64, lon: f64, h: f64, to_ntf: bool) -> Option<Step> {
    let (src, dst) = if to_ntf {
        (grs80(), clarke1880_ign())
    } else {
        (clarke1880_ign(), grs80())
    };
    let a = frames::to_ecef(&src, lat.to_radians(), lon.to_radians(), h);
    let at = if to_ntf {
        (lat, lon)
    } else {
        let p = (a.0 + MEAN[0], a.1 + MEAN[1], a.2 + MEAN[2]);
        let (la, lo, _) = geographic(&dst, p)?;
        (la, lo)
    };
    let t = g.at(at.0, at.1)?;
    let s = if to_ntf { -1.0 } else { 1.0 };
    let b = (a.0 + s * t[0], a.1 + s * t[1], a.2 + s * t[2]);
    Some(Step {
        point: geographic(&dst, b)?,
        from: a,
        to: b,
        t,
        at,
    })
}
