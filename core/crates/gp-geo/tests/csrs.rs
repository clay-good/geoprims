//! NAD83(CSRS) epoch propagation against the worked example the EPSG
//! registry prints for method 1114 (Geographic3D offset using NEU velocity
//! grid): a point in Manitoba from NAD83(CSRS)v6 at 2010.0 to v3 at 1997.0,
//! with the interpolated velocities, the rates and the result printed, and
//! back.
//!
//! The example's velocities (north −1.00, east 2.46, up −1.85 mm/yr) cannot
//! come from the v7 grid as PROJ-data publishes it: no node within half a
//! degree of the point has an east velocity above 2.437 mm/yr, and the grid
//! read there gives −0.99, 2.42 and −1.84 bilinearly and −0.99, 2.43 and
//! −1.84 by a biquadratic. So the steps after the interpolation are checked
//! from the printed velocities, and the interpolation separately, against
//! the nodes.

use gp_geo::csrs::{self, Grids};
use gp_geo::vgrid::Grid;

fn package(c: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../../assets/data/nad83v70vg/7.0/v{c}.grid",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).expect("the committed NAD83v70VG package")
}

fn dms(d: f64, m: f64, s: f64) -> f64 {
    d + m / 60.0 + s / 3600.0
}

#[test]
fn epsgs_worked_example_from_its_printed_velocities() {
    let (lat, lon, h) = (dms(49.0, 53.0, 9.2927), -dms(99.0, 54.0, 41.0572), 373.795);
    let v = [-1.00, 2.46, -1.85];
    let s = csrs::apply(v, lat, lon, h, 2010.0, 1997.0);
    // The rates of latitude and longitude, printed to eight figures.
    assert!(
        (s.rates.0 - -1.569_069_6e-10).abs() < 5e-17,
        "{}",
        s.rates.0
    );
    assert!((s.rates.1 - 5.974_038_4e-10).abs() < 5e-17, "{}", s.rates.1);
    let (la, lo, hh) = s.point;
    assert!(
        (la - dms(49.0, 53.0, 9.2931)).abs() < 0.00005 / 3600.0,
        "{la}"
    );
    assert!(
        (lo - -dms(99.0, 54.0, 41.0588)).abs() < 0.00005 / 3600.0,
        "{lo}"
    );
    assert!((hh - 373.819).abs() < 0.0005, "{hh}");
    // The reverse, 1997.0 to 2010.0 from the printed position with the same
    // velocities, returns the start.
    let r = csrs::apply(
        v,
        dms(49.0, 53.0, 9.2931),
        -dms(99.0, 54.0, 41.0588),
        373.819,
        1997.0,
        2010.0,
    );
    let (la, lo, hh) = r.point;
    assert!((la - lat).abs() < 0.00005 / 3600.0, "{la}");
    assert!((lo - lon).abs() < 0.00005 / 3600.0, "{lo}");
    assert!((hh - h).abs() < 0.0005, "{hh}");
}

#[test]
fn the_grid_reads_its_own_nodes_and_stays_between_them() {
    let (e, n, u) = (package("e"), package("n"), package("u"));
    let g = Grids {
        east: Grid::parse(&e).unwrap(),
        north: Grid::parse(&n).unwrap(),
        up: Grid::parse(&u).unwrap(),
    };
    // The nodes around the example point, as the file holds them (north,
    // east, up at 50°N 100°W and 49.75°N 99.75°W).
    let at = |lat: f64, lon: f64| g.at(lat, lon).unwrap();
    for (got, want) in at(50.0, -100.0).into_iter().zip([-1.013, 2.437, -1.742]) {
        assert!((got - want).abs() < 5e-4, "{got}");
    }
    for (got, want) in at(49.75, -99.75).into_iter().zip([-0.974, 2.401, -1.946]) {
        assert!((got - want).abs() < 5e-4, "{got}");
    }
    // At the example point the velocities sit inside the four nodes' range.
    let v = at(dms(49.0, 53.0, 9.2927), -dms(99.0, 54.0, 41.0572));
    assert!((-1.014..=-0.952).contains(&v[0]), "{v:?}");
    assert!((2.401..=2.437).contains(&v[1]), "{v:?}");
    assert!((-2.026..=-1.662).contains(&v[2]), "{v:?}");
}
