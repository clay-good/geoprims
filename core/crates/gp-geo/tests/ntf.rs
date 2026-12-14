//! NTF to RGF93 by IGN's gr3df97a against the worked example the EPSG
//! registry prints for method 1087 (Geocentric translation by grid
//! interpolation, IGN), read from the committed packages. The example prints
//! every intermediate: IGN's approximate RGF93 position, the four grid nodes
//! and the interpolated translation, the NTF geocentric coordinates, and the
//! RGF93 result; then the same point in reverse.

use gp_geo::ntf::{self, Grids};
use gp_geo::vgrid::Grid;

fn package(axis: &str) -> Vec<u8> {
    let path = format!(
        "{}/../../../assets/data/gr3df97a/1997/t{axis}.grid",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(path).expect("the committed gr3df97a package")
}

fn dms(d: f64, m: f64, s: f64) -> f64 {
    d + m / 60.0 + s / 3600.0
}

#[test]
fn epsgs_worked_example_with_every_intermediate() {
    let (x, y, z) = (package("x"), package("y"), package("z"));
    let g = Grids {
        x: Grid::parse(&x).unwrap(),
        y: Grid::parse(&y).unwrap(),
        z: Grid::parse(&z).unwrap(),
    };
    // The four nodes the example prints, to the millimetre.
    for (lat, lon, t) in [
        (48.9, 2.4, [-168.275, -58.606, 320.189]),
        (48.9, 2.5, [-168.253, -58.554, 320.165]),
        (48.8, 2.4, [-168.252, -58.630, 320.170]),
        (48.8, 2.5, [-168.204, -58.594, 320.125]),
    ] {
        let got = g.at(lat, lon).unwrap();
        for k in 0..3 {
            assert!((got[k] - t[k]).abs() < 5e-4, "node {lat} {lon}: {got:?}");
        }
    }
    let (lat, lon) = (dms(48.0, 50.0, 40.2441), dms(2.0, 25.0, 32.4187));
    let s = ntf::transform(&g, lat, lon, 0.0, false).unwrap();
    // IGN's approximate RGF93 position, by the mean translation. The
    // longitude comes out 5.4e-9° (0.4 mm) from the eight decimals printed,
    // a hair more than their rounding; this position only chooses where to
    // interpolate, and 0.4 mm moves the translation by under a micrometre.
    assert!((s.at.0 - 48.844_443_52).abs() < 1e-8, "{:?}", s.at);
    assert!((s.at.1 - 2.424_952_03).abs() < 1e-8, "{:?}", s.at);
    // The interpolated translation. The example's Z line prints +320.189,
    // the value of the first node, but its sum uses 320.170, which is what
    // the interpolation gives.
    for (k, t) in [-168.253, -58.609, 320.170].into_iter().enumerate() {
        assert!((s.t[k] - t).abs() < 5e-4, "{:?}", s.t);
    }
    for (got, want) in [
        (s.from.0, 4_201_905.725),
        (s.from.1, 177_998.072),
        (s.from.2, 4_778_904.260),
    ] {
        assert!((got - want).abs() < 5e-4, "{got} against {want}");
    }
    // The example adds the two printed, millimetre-rounded numbers, so its
    // sums can be a millimetre out.
    for (got, want) in [
        (s.to.0, 4_201_737.472),
        (s.to.1, 177_939.463),
        (s.to.2, 4_779_224.430),
    ] {
        assert!((got - want).abs() < 1e-3, "{got} against {want}");
    }
    // The RGF93 result, printed to a ten-thousandth of a second.
    let (la, lo, _) = s.point;
    assert!(
        (la - dms(48.0, 50.0, 40.0050)).abs() < 0.00005 / 3600.0,
        "{la}"
    );
    assert!(
        (lo - dms(2.0, 25.0, 29.8960)).abs() < 0.00005 / 3600.0,
        "{lo}"
    );

    // The reverse from the printed RGF93 position, height 0.
    let r = ntf::transform(
        &g,
        dms(48.0, 50.0, 40.0050),
        dms(2.0, 25.0, 29.8960),
        0.0,
        true,
    )
    .unwrap();
    for (k, t) in [-168.253, -58.609, 320.170].into_iter().enumerate() {
        assert!((r.t[k] - t).abs() < 5e-4, "{:?}", r.t);
    }
    for (got, want) in [
        (r.from.0, 4_201_709.097),
        (r.from.1, 177_938.261),
        (r.from.2, 4_779_191.937),
        (r.to.0, 4_201_877.350),
        (r.to.1, 177_996.870),
        (r.to.2, 4_778_871.767),
    ] {
        assert!((got - want).abs() < 1e-3, "{got} against {want}");
    }
    let (la, lo, _) = r.point;
    assert!((la - lat).abs() < 0.0005 / 3600.0, "{la}");
    assert!((lo - lon).abs() < 0.0005 / 3600.0, "{lo}");
}
