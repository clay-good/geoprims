//! Elevation profile (raster/terrain-analysis, "Elevation profile"): the
//! ground along a path across a grid of elevations the user enters, sampled
//! no coarser than the grid, with the climb, the drop, the steepest grade, and
//! on request the Earth's bulge for drawing straight sight lines over it.
//!
//! Until the terrain tiles are hosted, the grid is the reader's own: a survey,
//! a site model, or a DEM clip exported as numbers, read the way the contour
//! tool reads it. On a geographic grid the path's edges are WGS 84 geodesics;
//! on a meter grid they are straight lines between rows and columns.

use geographiclib_rs::{DirectGeodesic, Geodesic, InverseGeodesic};
use gp_base::ErrorCode;
use gp_base::angle::{accept_lon, check_lat};
use gp_base::error::{ToolError, Warning};
use gp_base::json::Json;
use gp_base::tool::{
    Assumption, Ctx, Example, Field, Kind, Layer, Precision, Q, Reference, Related, ToolDef,
};
use gp_base::units::{self, Quantity as QT};
use libm::{ceil, floor, hypot};
use serde_json::{Map, Value};

use crate::contour::{MAX_SIDE, ROW, grid_georef, read_grid};
use crate::terrain::degree_lengths;

/// Samples allowed in one profile.
const MAX_SAMPLES: usize = 20_000;
/// Vertices allowed in the path.
const MAX_VERTICES: usize = 1_000;
/// Mean Earth radius for the bulge, as the line-of-sight tool uses it.
const R_DEFAULT: f64 = 6_371_000.0;

const KARNEY: Reference = Reference {
    title: "Algorithms for geodesics",
    issuer: "Karney, C. F. F., Journal of Geodesy",
    year: 2013,
    edition: "Vol. 87, No. 1",
    locator: "pp. 43-55: the inverse and direct problems, used to step along each edge",
    url: "https://doi.org/10.1007/s00190-012-0578-z",
};
const GDALLOCATIONINFO: Reference = Reference {
    title: "gdallocationinfo",
    issuer: "GDAL/OGR contributors, Open Source Geospatial Foundation",
    year: 2026,
    edition: "GDAL 3.13.3 documentation",
    locator: "-r nearest|bilinear: the value at a location, read from the grid by nearest or bilinear resampling",
    url: "https://gdal.org/en/stable/programs/gdallocationinfo.html",
};
const ITU_P530: Reference = Reference {
    title: "ITU-R P.530: Propagation data and prediction methods for terrestrial line-of-sight systems",
    issuer: "International Telecommunication Union",
    year: 2025,
    edition: "P.530-19 (09/2025)",
    locator: "Section 2.2.1: the effective Earth radius and the path profile drawn on it",
    url: "https://www.itu.int/rec/R-REC-P.530",
};

const fn meters(name: &'static str, title: &'static str, help: &'static str) -> Field {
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
const fn km(name: &'static str, title: &'static str, help: &'static str) -> Field {
    Field::new(
        name,
        title,
        help,
        Kind::Quantity {
            q: QT::Distance,
            unit: "km",
        },
    )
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

const VERTEX: &[Field] = &[
    angle(
        "lat",
        "Latitude",
        "On a geographic grid, north positive, like 40.0012",
    )
    .angle_range("[-90,90]"),
    angle(
        "lon",
        "Longitude",
        "On a geographic grid, east positive, like -105.0031",
    )
    .angle_range("[-180,180)"),
    Field::new(
        "row",
        "Row",
        "Counted from 1 at the north row; decimals fall between rows, like 2.5",
        Kind::Number { min: 1.0, max: 1e6 },
    ),
    Field::new(
        "column",
        "Column",
        "Counted from 1 at the west column; decimals fall between columns, like 3.25",
        Kind::Number { min: 1.0, max: 1e6 },
    ),
];

const SAMPLE: &[Field] = &[
    km("distance", "Distance", "Along the path from its start").precision(Precision::Decimals(4)),
    meters(
        "elevation",
        "Elevation",
        "The ground there; absent where the grid has no data",
    )
    .precision(Precision::Decimals(2))
    .optional(),
    meters(
        "with_bulge",
        "With the Earth's bulge",
        "The elevation raised by the bulge d1 × d2 / (2 Re), for drawing straight sight lines",
    )
    .precision(Precision::Decimals(2))
    .optional(),
    angle("lat", "Latitude", "On a geographic grid")
        .precision(Precision::Decimals(7))
        .optional()
        .angle_range("[-90,90]"),
    angle("lon", "Longitude", "On a geographic grid")
        .precision(Precision::Decimals(7))
        .optional()
        .angle_range("[-180,180)"),
];

pub static PROFILE: ToolDef = ToolDef {
    id: "raster.terrain.profile",
    title: "Elevation profile along a path",
    summary: "The ground along a path across a grid of elevations, sampled no coarser than the grid: distance and elevation pairs, the lowest and highest points, the total climb and drop, and the steepest grade, with the Earth's bulge on request.",
    aliases: &[
        "elevation profile",
        "terrain profile",
        "ground profile along a line",
        "elevation along a path",
    ],
    keywords: &[
        "profile",
        "elevation",
        "DEM",
        "terrain",
        "ascent",
        "descent",
        "grade",
        "bilinear",
        "Earth curvature",
        "bulge",
    ],
    inputs: &[
        Field::new(
            "elevations",
            "Elevation grid",
            "Rows of elevations in meters, north row first, west to east, like 101.2, 100.6, 100.2",
            Kind::List {
                items: ROW,
                min: 2,
                max: MAX_SIDE,
            },
        )
        .required()
        .core(),
        Field::new(
            "path",
            "Path",
            "Two or more points in order, as latitude and longitude on a geographic grid or as row and column, like row 1.5, column 2",
            Kind::List {
                items: VERTEX,
                min: 2,
                max: MAX_VERTICES,
            },
        )
        .required()
        .core(),
        meters(
            "cell_size",
            "Cell size",
            "The ground distance between grid points, like 30 m",
        )
        .core(),
        Field::new(
            "cell_degrees",
            "Cell size in degrees",
            "For a north-up geographic grid, like 0.000277778 (one arc second)",
            Kind::Number {
                min: 0.0,
                max: 10.0,
            },
        )
        .core(),
        angle(
            "north_west_lat",
            "North-west latitude",
            "Latitude of the first grid point, like 40.0",
        )
        .angle_range("[-90,90]"),
        angle(
            "north_west_lon",
            "North-west longitude",
            "Longitude of the first grid point, like -105.0",
        )
        .angle_range("[-180,180)"),
        meters(
            "spacing",
            "Sample spacing",
            "At most the grid's cell size (the default), like 10 m",
        ),
        Field::new(
            "interpolation",
            "Interpolation",
            "bilinear between the four nearest grid points (default), or nearest, like bilinear",
            Kind::Choice(&["bilinear", "nearest"]),
        ),
        Field::new(
            "earth_bulge",
            "Add the Earth's bulge",
            "yes adds d1 × d2 / (2 Re) to each sample for drawing straight sight lines; no (default), like yes",
            Kind::Choice(&["no", "yes"]),
        ),
        Field::new(
            "k",
            "Refraction coefficient k",
            "For the bulge: 0.13 optical (default), 0.25 radio (4/3 Earth), 0 none",
            Kind::Number {
                min: -1.0,
                max: 0.9,
            },
        ),
        Field::new(
            "no_data",
            "No-data value",
            "A value that marks a missing elevation, like -9999",
            Kind::Number {
                min: -1e12,
                max: 1e12,
            },
        ),
    ],
    outputs: &[
        km("length", "Path length", "Along the path, like 10 km").precision(Precision::Decimals(4)),
        Field::new(
            "samples",
            "Samples",
            "Points the ground was read at, both ends included, like 335",
            Kind::Number { min: 0.0, max: 1e9 },
        )
        .precision(Precision::Decimals(0)),
        meters(
            "spacing_used",
            "Sample spacing",
            "The longest step between samples",
        )
        .precision(Precision::Decimals(3)),
        meters("lowest", "Lowest elevation", "On the path").precision(Precision::Decimals(2)),
        km("lowest_at", "Lowest at", "Distance from the start").precision(Precision::Decimals(4)),
        meters("highest", "Highest elevation", "On the path").precision(Precision::Decimals(2)),
        km("highest_at", "Highest at", "Distance from the start")
            .precision(Precision::Decimals(4)),
        meters(
            "ascent",
            "Total climb",
            "Every rise between samples added up",
        )
        .precision(Precision::Decimals(2)),
        meters(
            "descent",
            "Total drop",
            "Every fall between samples added up",
        )
        .precision(Precision::Decimals(2)),
        Field::new(
            "max_grade",
            "Steepest grade, percent",
            "Rise or fall over run between two samples, whichever is steeper",
            Kind::Number {
                min: 0.0,
                max: 1e12,
            },
        )
        .precision(Precision::Decimals(1)),
        km(
            "max_grade_at",
            "Steepest grade at",
            "Distance from the start to where that step begins",
        )
        .precision(Precision::Decimals(4)),
        Field::new(
            "max_grade_direction",
            "Steepest grade runs",
            "uphill or downhill, going along the path",
            Kind::Text { max_len: 8 },
        ),
        meters(
            "max_bulge",
            "Largest bulge",
            "At the middle of the path, L² / (8 Re), when the bulge is added",
        )
        .precision(Precision::Decimals(2))
        .optional(),
        Field::new(
            "no_data_samples",
            "Samples without data",
            "Read where the grid has no data, left out of the totals",
            Kind::Number { min: 0.0, max: 1e9 },
        )
        .precision(Precision::Decimals(0)),
        Field::new(
            "profile",
            "Along the path",
            "Every sample, from the start",
            Kind::List {
                items: SAMPLE,
                min: 2,
                max: MAX_SAMPLES,
            },
        ),
    ],
    errors: &[
        ErrorCode::InvalidInput,
        ErrorCode::OutOfDomain,
        ErrorCode::LimitExceeded,
    ],
    warnings: &[
        "INPUT_NORMALIZED",
        "UNIT_ASSUMED",
        "PROFILE_NO_DATA",
        "EXPERIMENTAL_TOOL",
    ],
    model: "Each edge of the path is cut into n = ⌈length / spacing⌉ equal steps, the spacing at most the grid's cell size (the shorter of its north-south and east-west steps, taken at the latitude farthest from the equator on a geographic grid). On a geographic grid the edges are WGS 84 geodesics, stepped by Karney's inverse and direct solutions; on a meter grid they are straight lines between rows and columns. Each sample's elevation is the bilinear blend of the four grid points around it (or the nearest grid point), grid points being the elevations' own positions. Climb and drop add every rise and fall between neighboring samples with data; a grade is the rise or fall over the step's length. The optional bulge adds d1 × d2 / (2 Re) to each sample, Re = R / (1 − k)",
    accuracy: "Exact for the surface made by blending the grid points, at the samples taken; the ground between grid points is only as well known as the grid. Climb and drop grow as the sampling gets finer over rough ground, so compare them only at the same spacing",
    when_to_use: "Use this to see the ground along a route across a small elevation grid: a hiking or haul road, a pipeline or power-line corridor, a drone transect, or a radio path before checking its line of sight. Enter the grid the way the contour tool takes it, then the path as points, and it gives the elevation every cell or closer along the way, the lowest and highest points, the total climb and drop, and the steepest grade, with the Earth's bulge added when a long profile will carry straight sight lines.",
    limitations: "The grid must be regular, north-up, and unrotated, with elevations in meters, and every path point must lie within the grid's outer row and column of points. A meter grid is square-celled and its path is given as rows and columns; a path in latitude and longitude needs a geographic grid. The ground is read from the grid, so a peak or a gully narrower than a cell is smoothed away, and a surface model such as Copernicus GLO-30 includes buildings and trees. The bulge is the usual planner's parabola, and real refraction varies with the weather. At most 300 by 300 grid points, 1,000 path points, and 20,000 samples.",
    references: &[KARNEY, GDALLOCATIONINFO, ITU_P530],
    examples: &[
        Example {
            id: "primary",
            title: "Across a geographic hill at one arc second",
            input: r#"{"elevations":[{"row":"1812, 1818, 1825, 1829, 1826, 1820"},{"row":"1815, 1824, 1836, 1842, 1835, 1824"},{"row":"1817, 1829, 1848, 1857, 1844, 1828"},{"row":"1814, 1826, 1841, 1849, 1838, 1825"},{"row":"1810, 1817, 1827, 1831, 1826, 1818"}],"path":[{"lat":39.99995,"lon":-105.0001},{"lat":39.99905,"lon":-104.9990}],"cell_degrees":0.000277778,"north_west_lat":40,"north_west_lon":-105.0003}"#,
            source: "GeographicLib 2.1 for Python steps the geodesic and GDAL 3.13.3 gdallocationinfo -r bilinear reads each sample from the same grid as a GeoTIFF (tools/vectors/gen_profile.py)",
        },
        Example {
            id: "local",
            title: "A haul road on a 10 m site grid, with the bulge",
            input: r#"{"elevations":[{"row":"212.4, 213.1, 214.0, 214.8, 215.2"},{"row":"211.9, 212.6, 213.7, 214.5, 215.0"},{"row":"211.2, 212.0, 213.1, 214.1, 214.6"},{"row":"210.8, 211.5, 212.4, 213.6, 214.2"}],"path":[{"row":4,"column":1},{"row":2,"column":3},{"row":1,"column":5}],"cell_size":"10 m","earth_bulge":"yes"}"#,
            source: "NumPy bilinear sampling on the same grid (tools/vectors/gen_profile.py)",
        },
    ],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "profile-chart",
        map: &[],
    }],
    related: &[
        Related {
            id: "raster.terrain.line-of-sight",
            reason: "next",
        },
        Related {
            id: "raster.terrain.contours",
            reason: "alternative",
        },
        Related {
            id: "survey.earthwork.profile-grades",
            reason: "alternative",
        },
    ],
    assumptions: &[
        Assumption {
            name: "WGS 84 semi-major axis, for geodesic edges and geographic grid spacing",
            value: "6378137",
            unit: "m",
            source: "nga-wgs84",
        },
        Assumption {
            name: "WGS 84 inverse flattening, for geodesic edges and geographic grid spacing",
            value: "298.257223563",
            unit: "1",
            source: "nga-wgs84",
        },
        Assumption {
            name: "Earth radius for the bulge, GRS 80's mean radius R1 (6,371,008.771 m) rounded to the kilometer",
            value: "6371000",
            unit: "m",
            source: "grs80",
        },
        Assumption {
            name: "Default visible-light refraction coefficient k, for the bulge",
            value: "0.13",
            unit: "1",
            source: "esri-viewshed",
        },
    ],
    sentence: "The {length} path climbs {ascent} and drops {descent}, from {lowest} to {highest}, read at {samples} points. Its steepest grade is {max_grade}% {max_grade_direction}.",
    limits: &[("batchRows", MAX_SIDE as u64)],
    run: run_profile,
    ..ToolDef::BLANK
};

/// A grid position, zero-based fractional (row, column), from a path vertex.
enum Vertex {
    Grid(f64, f64),
    LatLon(f64, f64),
}

fn number(v: Option<&Value>, at: &str, title: &str) -> Result<Option<f64>, ToolError> {
    match v.filter(|v| !v.is_null()) {
        None => Ok(None),
        Some(Value::Number(n)) => Ok(n.as_f64()),
        Some(Value::String(s)) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .map(Some)
            .ok_or_else(|| ToolError::invalid(at, format!("{title} must be a number."))),
        Some(_) => Err(ToolError::invalid(at, format!("{title} must be a number."))),
    }
}

fn read_vertex(
    ctx: &mut Ctx,
    i: usize,
    row: &Map<String, Value>,
    h: usize,
    w: usize,
) -> Result<Vertex, ToolError> {
    let deg = units::by_symbol(QT::Angle, "deg").expect("deg");
    let lat = ctx.row_quantity("path", i, row, "lat")?.map(|v| v.to(deg));
    let lon = ctx.row_quantity("path", i, row, "lon")?.map(|v| v.to(deg));
    let r = number(row.get("row"), &format!("/path/{i}/row"), "Row")?;
    let c = number(row.get("column"), &format!("/path/{i}/column"), "Column")?;
    match (lat, lon, r, c) {
        (Some(lat), Some(lon), None, None) => {
            let lat = check_lat(lat, &format!("/path/{i}/lat"))?;
            let (lon, warning) = accept_lon(lon, &format!("/path/{i}/lon"))?;
            ctx.warnings.extend(warning);
            Ok(Vertex::LatLon(lat, lon))
        }
        (None, None, Some(r), Some(c)) => {
            for (v, n, name) in [(r, h, "row"), (c, w, "column")] {
                if !(1.0..=n as f64).contains(&v) {
                    return Err(ToolError::new(
                        ErrorCode::OutOfDomain,
                        format!(
                            "Point {} is at {name} {v}, outside the grid's 1 to {n}.",
                            i + 1
                        ),
                    )
                    .at(&format!("/path/{i}/{name}")));
                }
            }
            Ok(Vertex::Grid(r - 1.0, c - 1.0))
        }
        _ => Err(ToolError::invalid(
            &format!("/path/{i}"),
            format!(
                "Point {} needs either a latitude and longitude or a row and column, not a mix.",
                i + 1
            ),
        )
        .hint("Like row 2.5, column 3, or lat 40.0012, lon -105.0031")),
    }
}

/// The grid's value at zero-based fractional (r, c), or NaN where a grid
/// point it needs has no data.
fn sample(z: &[Vec<f64>], r: f64, c: f64, nearest: bool) -> f64 {
    let (h, w) = (z.len(), z[0].len());
    if nearest {
        let (i, j) = (floor(r + 0.5) as usize, floor(c + 0.5) as usize);
        return z[i.min(h - 1)][j.min(w - 1)];
    }
    let (i, j) = (
        (floor(r) as usize).min(h - 2),
        (floor(c) as usize).min(w - 2),
    );
    let (fr, fc) = (r - i as f64, c - j as f64);
    let at = |a: usize, b: usize, wt: f64| if wt == 0.0 { 0.0 } else { wt * z[a][b] };
    // A grid point with no weight does not count, so a sample exactly on a
    // grid line beside a gap still reads.
    at(i, j, (1.0 - fr) * (1.0 - fc))
        + at(i, j + 1, (1.0 - fr) * fc)
        + at(i + 1, j, fr * (1.0 - fc))
        + at(i + 1, j + 1, fr * fc)
}

fn q(v: f64, qt: QT, s: &str) -> Q {
    Q {
        value: v,
        unit: units::by_symbol(qt, s).expect("registered unit"),
    }
}

/// One sample: distance from the start (m), grid position, and its place on
/// the earth when the grid has one.
struct Sample {
    s: f64,
    r: f64,
    c: f64,
    ll: Option<(f64, f64)>,
}

fn run_profile(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let m = units::by_symbol(QT::Length, "m").expect("m");
    let no_data = ctx.number("no_data")?;
    let z = read_grid(ctx, "elevations", no_data)?;
    let (h, w) = (z.len(), z[0].len());
    if h < 2 {
        return Err(ToolError::invalid(
            "/elevations",
            "Give at least two rows of elevations.",
        ));
    }
    let (dx, dy, georef) = grid_georef(ctx, &z)?;
    // The grid's resolution on the ground: on a geographic grid the
    // east-west step narrows away from the equator, so take it where it is
    // narrowest.
    let resolution = match georef {
        None => dx.min(dy),
        Some((lat, _, step)) => {
            let south = lat - (h - 1) as f64 * step;
            let far = if lat.abs() > south.abs() { lat } else { south };
            let (per_lat, per_lon) = degree_lengths(far);
            (step * per_lat).min(step * per_lon)
        }
    };
    if resolution.is_nan() || resolution <= 0.0 {
        return Err(ToolError::invalid(
            "/north_west_lat",
            "A geographic grid that reaches a pole has no east-west cell width there.",
        ));
    }
    let spacing = match ctx.quantity("spacing")?.map(|v| v.to(m)) {
        None => resolution,
        Some(s) if s.is_finite() && s > 0.0 && s <= resolution * (1.0 + 1e-12) => s,
        Some(s) if s.is_finite() && s > 0.0 => {
            return Err(ToolError::invalid(
                "/spacing",
                format!(
                    "The spacing can be at most the grid's cell size, {} m, so no cell is skipped.",
                    gp_base::display::number(
                        resolution,
                        Precision::Decimals(3),
                        ctx.options.format
                    )
                ),
            ));
        }
        Some(_) => {
            return Err(ToolError::invalid(
                "/spacing",
                "The sample spacing must be more than zero.",
            ));
        }
    };
    let nearest = ctx.choice("interpolation")? == Some("nearest");
    let bulge = ctx.choice("earth_bulge")? == Some("yes");
    let k = ctx.number("k")?.unwrap_or(0.13);

    let rows = ctx.rows("path")?;
    let mut verts = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        verts.push(read_vertex(ctx, i, row, h, w)?);
    }

    // Walk the edges, emitting samples. The last vertex of one edge is the
    // first of the next, so it is emitted once.
    let mut out: Vec<Sample> = Vec::new();
    let mut total = 0.0;
    // Samples so far, counting the first: each edge adds its steps.
    let mut count = 1usize;
    let mut budget = |steps: f64| -> Result<usize, ToolError> {
        let n = steps.max(1.0);
        if count as f64 + n > MAX_SAMPLES as f64 {
            return Err(ToolError::new(
                ErrorCode::LimitExceeded,
                format!(
                    "The path would need more than {MAX_SAMPLES} samples at this spacing. Use a wider spacing or a shorter path."
                ),
            )
            .at("/path"));
        }
        count += n as usize;
        Ok(n as usize)
    };
    match georef {
        None => {
            let pos = |v: &Vertex| match *v {
                Vertex::Grid(r, c) => Ok((r, c)),
                Vertex::LatLon(..) => Err(()),
            };
            let mut prev: Option<(f64, f64)> = None;
            for (i, v) in verts.iter().enumerate() {
                let (r, c) = pos(v).map_err(|_| {
                    ToolError::invalid(
                        &format!("/path/{i}"),
                        "A path in latitude and longitude needs a geographic grid: give cell_degrees with both north-west coordinates, or give the path as rows and columns.",
                    )
                })?;
                let Some((r0, c0)) = prev else {
                    out.push(Sample {
                        s: 0.0,
                        r,
                        c,
                        ll: None,
                    });
                    prev = Some((r, c));
                    continue;
                };
                let len = hypot((r - r0) * dy, (c - c0) * dx);
                if len == 0.0 {
                    return Err(same_point(i));
                }
                let n = budget(ceil(len / spacing * (1.0 - 1e-12)))?;
                for j in 1..=n {
                    let t = j as f64 / n as f64;
                    out.push(Sample {
                        s: total + len * t,
                        r: r0 + (r - r0) * t,
                        c: c0 + (c - c0) * t,
                        ll: None,
                    });
                }
                total += len;
                prev = Some((r, c));
            }
        }
        Some((lat0, lon0, step)) => {
            let span = (w - 1) as f64 * step;
            let to_grid = |lat: f64, lon: f64| {
                let r = (lat0 - lat) / step;
                // East of the north-west point, across the antimeridian if
                // need be; a hair west of it stays a hair west.
                let mut d = (lon - lon0).rem_euclid(360.0);
                if d > span && d > 180.0 {
                    d -= 360.0;
                }
                (r, d / step)
            };
            let g = Geodesic::wgs84();
            let mut prev: Option<(f64, f64)> = None;
            for (i, v) in verts.iter().enumerate() {
                let (lat, lon) = match *v {
                    Vertex::LatLon(lat, lon) => {
                        let (r, c) = to_grid(lat, lon);
                        let tol = 1e-9;
                        if !(-tol..=(h - 1) as f64 + tol).contains(&r)
                            || !(-tol..=(w - 1) as f64 + tol).contains(&c)
                        {
                            return Err(ToolError::new(
                                ErrorCode::OutOfDomain,
                                format!(
                                    "Point {} at {lat}, {lon} is outside the grid's points.",
                                    i + 1
                                ),
                            )
                            .at(&format!("/path/{i}")));
                        }
                        (lat, lon)
                    }
                    Vertex::Grid(r, c) => (lat0 - r * step, wrap(lon0 + c * step)),
                };
                let Some((la0, lo0)) = prev else {
                    let (r, c) = to_grid(lat, lon);
                    out.push(Sample {
                        s: 0.0,
                        r,
                        c,
                        ll: Some((lat, lon)),
                    });
                    prev = Some((lat, lon));
                    continue;
                };
                let (len, azi, _, _): (f64, f64, f64, f64) = g.inverse(la0, lo0, lat, lon);
                if len == 0.0 {
                    return Err(same_point(i));
                }
                let n = budget(ceil(len / spacing * (1.0 - 1e-12)))?;
                for j in 1..=n {
                    let (la, lo) = if j == n {
                        (lat, lon)
                    } else {
                        let (la, lo, _): (f64, f64, f64) =
                            g.direct(la0, lo0, azi, len * j as f64 / n as f64);
                        (la, wrap(lo))
                    };
                    let (r, c) = to_grid(la, lo);
                    // A geodesic between two points of the grid can bow a
                    // hair past its edge; anything more is outside it.
                    let tol = 1e-6;
                    if !(-tol..=(h - 1) as f64 + tol).contains(&r)
                        || !(-tol..=(w - 1) as f64 + tol).contains(&c)
                    {
                        return Err(ToolError::new(
                            ErrorCode::OutOfDomain,
                            format!(
                                "The edge from point {i} to point {} leaves the grid.",
                                i + 1
                            ),
                        )
                        .at(&format!("/path/{i}")));
                    }
                    out.push(Sample {
                        s: total + len * j as f64 / n as f64,
                        r: r.clamp(0.0, (h - 1) as f64),
                        c: c.clamp(0.0, (w - 1) as f64),
                        ll: Some((la, lo)),
                    });
                }
                total += len;
                prev = Some((lat, lon));
            }
        }
    }

    let el: Vec<f64> = out.iter().map(|p| sample(&z, p.r, p.c, nearest)).collect();
    let valid = el.iter().filter(|v| !v.is_nan()).count();
    if valid == 0 {
        return Err(ToolError::invalid(
            "/path",
            "Every sample along the path falls on no-data cells.",
        ));
    }
    let gaps = el.len() - valid;
    if gaps > 0 {
        ctx.warnings.push(Warning::new(
            "PROFILE_NO_DATA",
            format!(
                "{gaps} of {} samples fall where the grid has no data; the totals leave them out.",
                el.len()
            ),
        ));
    }
    let (mut lo, mut lo_at, mut hi, mut hi_at) = (f64::INFINITY, 0.0, f64::NEG_INFINITY, 0.0);
    for (p, &e) in out.iter().zip(&el) {
        if e < lo {
            (lo, lo_at) = (e, p.s);
        }
        if e > hi {
            (hi, hi_at) = (e, p.s);
        }
    }
    let (mut up, mut down, mut grade, mut grade_at, mut grade_up) = (0.0, 0.0, 0.0, 0.0, true);
    let mut longest: f64 = 0.0;
    for i in 1..out.len() {
        let ds = out[i].s - out[i - 1].s;
        longest = longest.max(ds);
        let dz = el[i] - el[i - 1];
        if dz.is_nan() {
            continue;
        }
        if dz > 0.0 {
            up += dz;
        } else {
            down -= dz;
        }
        let g = dz.abs() / ds * 100.0;
        if g > grade {
            (grade, grade_at, grade_up) = (g, out[i - 1].s, dz > 0.0);
        }
    }
    let re = R_DEFAULT / (1.0 - k);
    let lift = |s: f64| s * (total - s) / (2.0 * re);

    // The table reports in the units of the summary it sits under.
    let (du, eu) = (ctx.output_unit("length"), ctx.output_unit("lowest"));
    let au = units::by_symbol(QT::Angle, "deg").expect("deg");
    let mut table = Vec::with_capacity(out.len());
    for (p, &e) in out.iter().zip(&el) {
        let mut row = vec![(
            "distance",
            ctx.emit("distance", q(p.s, QT::Distance, "m"), du),
        )];
        if !e.is_nan() {
            row.push((
                "elevation",
                ctx.emit("elevation", q(e, QT::Length, "m"), eu),
            ));
            if bulge {
                row.push((
                    "with_bulge",
                    ctx.emit("with_bulge", q(e + lift(p.s), QT::Length, "m"), eu),
                ));
            }
        }
        if let Some((la, lo)) = p.ll {
            row.push(("lat", ctx.emit("lat", q(la, QT::Angle, "deg"), au)));
            row.push(("lon", ctx.emit("lon", q(lo, QT::Angle, "deg"), au)));
        }
        table.push(Json::obj(row));
    }
    ctx.model = Some(format!(
        "{} interpolation on a {} grid, samples at most {spacing} m apart{}",
        if nearest { "Nearest" } else { "Bilinear" },
        if georef.is_some() {
            "geographic (WGS 84 geodesic edges)"
        } else {
            "meter"
        },
        if bulge {
            format!("; bulge on an effective radius of {re:.0} m (k = {k})")
        } else {
            String::new()
        }
    ));

    let mut res = vec![
        ("length", ctx.out("length", q(total, QT::Distance, "m"))),
        ("samples", Json::Num(out.len() as f64)),
        (
            "spacing_used",
            ctx.out("spacing_used", q(longest, QT::Length, "m")),
        ),
        ("lowest", ctx.out("lowest", q(lo, QT::Length, "m"))),
        (
            "lowest_at",
            ctx.out("lowest_at", q(lo_at, QT::Distance, "m")),
        ),
        ("highest", ctx.out("highest", q(hi, QT::Length, "m"))),
        (
            "highest_at",
            ctx.out("highest_at", q(hi_at, QT::Distance, "m")),
        ),
        ("ascent", ctx.out("ascent", q(up, QT::Length, "m"))),
        ("descent", ctx.out("descent", q(down, QT::Length, "m"))),
        ("max_grade", Json::Num(grade)),
        (
            "max_grade_at",
            ctx.out("max_grade_at", q(grade_at, QT::Distance, "m")),
        ),
        (
            "max_grade_direction",
            Json::str(if grade_up { "uphill" } else { "downhill" }),
        ),
    ];
    if bulge {
        res.push((
            "max_bulge",
            ctx.out("max_bulge", q(lift(total / 2.0), QT::Length, "m")),
        ));
    }
    res.push(("no_data_samples", Json::Num(gaps as f64)));
    res.push(("profile", Json::Arr(table)));
    Ok(Json::obj(res))
}

fn wrap(lon: f64) -> f64 {
    gp_base::angle::wrap_lon(lon)
}

fn same_point(i: usize) -> ToolError {
    ToolError::invalid(
        &format!("/path/{i}"),
        format!("Point {} is the same as point {i}.", i + 1),
    )
}
