//! Survey: COGO, traverse closure and adjustment, area by coordinates,
//! horizontal and vertical curves, earthwork volumes, and the combined scale
//! factor (add-survey-suite). Results keep the linear unit the surveyor entered.

pub mod astro;
pub mod borrow;
pub mod closure;
pub mod direction;
pub mod dop;
pub mod edm;
pub mod gnss;
pub mod grade;
pub mod helmert;
pub mod intersect;
pub mod land;
pub mod layout;
pub mod leveling;
pub mod levelnet;
pub mod localize;
pub mod lsq;
pub mod partition;
pub mod profile;
pub mod radial;
pub mod reduction;
pub mod section;
pub mod sight;
pub mod spiral;
pub mod staking;
pub mod stationing;
pub mod stockpile;
pub mod vcurve;

use gp_base::ErrorCode;
use gp_base::display;
use gp_base::error::{ToolError, Warning};
use gp_base::json::Json;
use gp_base::tool::{
    Assumption, Ctx, Example, Field, Kind, Layer, Precision, Q, Reference, Registry, Related, Slot,
    ToolDef,
};
use gp_base::units::{self, Quantity as QT, Unit};
use libm::{acos, asin, atan, atan2, cos, hypot, sin, tan};
use serde_json::{Map, Value};

const GHILANI: Reference = Reference {
    title: "Elementary Surveying: An Introduction to Geomatics",
    issuer: "Ghilani, C. D., and Wolf, P. R., Pearson",
    year: 2021,
    edition: "16th edition",
    locator: "Chapters 10 (traverse computations), 12 (area), 24 (horizontal curves), 25 (vertical curves), 26 (volumes)",
    url: "https://www.pearson.com/en-us/subject-catalog/p/elementary-surveying-an-introduction-to-geomatics/P200000003148",
};
const AASHTO_GREEN_BOOK: Reference = Reference {
    title: "A Policy on Geometric Design of Highways and Streets (the Green Book)",
    issuer: "American Association of State Highway and Transportation Officials",
    year: 2018,
    edition: "7th edition",
    locator: "Table 3-34 (design controls for crest vertical curves) and Table 3-36 (sag), by design speed",
    url: "https://store.transportation.org/Item/CollectionDetail/180",
};
const STEM: Reference = Reference {
    title: "State Plane Coordinate System of 1983, NOAA Manual NOS NGS 5",
    issuer: "Stem, J. E., National Geodetic Survey",
    year: 1990,
    edition: "Reprint with corrections",
    locator: "Section 4 (grid scale factor, elevation factor, combined factor; R = 20,906,000 ft)",
    url: "https://geodesy.noaa.gov/library/pdfs/NOAA_Manual_NOS_NGS_0005.pdf",
};

pub(crate) fn unit(q: QT, s: &str) -> &'static Unit {
    units::by_symbol(q, s).expect("registered unit")
}

fn deg(v: f64) -> Q {
    Q {
        value: v,
        unit: unit(QT::Angle, "deg"),
    }
}

pub(crate) const fn len(name: &'static str, title: &'static str, help: &'static str) -> Field {
    Field::new(
        name,
        title,
        help,
        Kind::Quantity {
            q: QT::Length,
            unit: "ft",
        },
    )
}

pub(crate) const fn len_out(name: &'static str, title: &'static str, help: &'static str) -> Field {
    Field::new(
        name,
        title,
        help,
        Kind::Quantity {
            q: QT::Length,
            unit: "ft",
        },
    )
    .precision(Precision::Decimals(3))
}

/// The common linear unit of several values. US survey feet and international
/// feet may not be mixed (the 2 ppm trap); other units convert to the first.
pub(crate) fn common_unit(values: &[(&str, Q)]) -> Result<&'static Unit, ToolError> {
    let first = values
        .first()
        .map(|(_, q)| q.unit)
        .unwrap_or_else(|| unit(QT::Length, "ft"));
    let has = |s: &str| values.iter().any(|(_, q)| q.unit.symbol == s);
    if has("ft") && has("ftUS") {
        let field = values
            .iter()
            .find(|(_, q)| q.unit.symbol != first.symbol)
            .map_or("", |(f, _)| *f);
        return Err(ToolError::new(
            ErrorCode::UnitMismatch,
            "This mixes US survey feet and international feet, which differ by 2 parts per million (about 1 ft in 94 miles). Convert one explicitly.",
        )
        .at(field)
        .hint("Use units.length.ftus-to-ft to convert, then enter every value in one kind of foot."));
    }
    Ok(first)
}

// ---------------------------------------------------------------- inverse / forward

pub static INVERSE: ToolDef = ToolDef {
    id: "survey.cogo.inverse",
    stability: gp_base::tool::Stability::Stable,
    title: "Inverse between two coordinates",
    summary: "The bearing, azimuth, and horizontal distance between two plane-survey coordinates (northing, easting).",
    aliases: &["COGO inverse", "bearing and distance between points"],
    keywords: &[
        "inverse", "bearing", "distance", "COGO", "northing", "easting",
    ],
    inputs: &[
        len("northing1", "From northing", "Like 1000.000 ft")
            .required()
            .core(),
        len("easting1", "From easting", "Like 1000.000 ft")
            .required()
            .core(),
        len("northing2", "To northing", "Like 1100.000 ft")
            .required()
            .core(),
        len("easting2", "To easting", "Like 1100.000 ft")
            .required()
            .core(),
    ],
    outputs: &[
        Field::new(
            "bearing",
            "Bearing",
            "Quadrant bearing",
            Kind::Text { max_len: 24 },
        ),
        len_out(
            "distance",
            "Distance",
            "Horizontal distance, in the input unit",
        ),
        Field::new(
            "azimuth",
            "Azimuth",
            "North azimuth",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .precision(Precision::Decimals(6))
        .angle_range("[0,360)"),
    ],
    errors: &[ErrorCode::UnitMismatch],
    warnings: &["LEGACY_UNIT", "AZIMUTH_UNDEFINED", "UNIT_ASSUMED"],
    when_to_use: "Use this when you have two points on a plane grid, such as State Plane, UTM, or a local job grid, and need the bearing and distance between them: to stake a line, check a record call against found monuments, or set up a traverse course from coordinates. It also gives the azimuth in decimal degrees, which is what most data collectors and COGO programs expect when you key in a line by hand.",
    limitations: "The answer is a grid bearing and grid distance, because the method is plane geometry. It is not a ground distance until the combined factor is applied, and the bearing is referenced to grid north, not true or magnetic north. Latitude and longitude need a geodesic inverse instead.",
    model: "Plane coordinate geometry: azimuth = atan2(ΔE, ΔN), distance = √(ΔN² + ΔE²)",
    accuracy: "Exact for the plane (grid or assumed) coordinates given",
    references: &[GHILANI],
    examples: &[Example {
        id: "primary",
        title: "From (1,000, 1,000) to (1,100, 1,100)",
        input: r#"{"northing1":1000,"easting1":1000,"northing2":1100,"easting2":1100}"#,
        source: "add-survey-suite scenario: N 45°00'00\" E, 141.421",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "vector-diagram",
        map: &[("distance", "distance")],
    }],
    related: &[
        Related {
            id: "survey.cogo.forward",
            reason: "inverse",
        },
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "next",
        },
        Related {
            id: "survey.reduction.combined-factor",
            reason: "next",
        },
    ],
    sentence: "The bearing is {bearing} and the distance is {distance}.",
    limits: &[("batchRows", 10_000)],
    run: run_inverse,
    ..ToolDef::BLANK
};

fn run_inverse(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let names = ["northing1", "easting1", "northing2", "easting2"];
    let mut qs = Vec::new();
    for n in names {
        qs.push((n, ctx.req_quantity(n)?));
    }
    let u = common_unit(&qs.iter().map(|(n, q)| (*n, *q)).collect::<Vec<_>>())?;
    let v: Vec<f64> = qs.iter().map(|(_, q)| q.to(u)).collect();
    let (dn, de) = (v[2] - v[0], v[3] - v[1]);
    let d = hypot(dn, de);
    if d == 0.0 {
        ctx.warnings.push(Warning::new(
            "AZIMUTH_UNDEFINED",
            "The points coincide, so there is no direction between them.",
        ));
    }
    let az = gp_base::angle::wrap_azimuth(atan2(de, dn).to_degrees());
    Ok(Json::obj([
        ("bearing", Json::str(direction::bearing(az, 0))),
        ("distance", ctx.emit("distance", Q { value: d, unit: u }, u)),
        ("azimuth", ctx.out("azimuth", deg(az))),
    ]))
}

pub static FORWARD: ToolDef = ToolDef {
    id: "survey.cogo.forward",
    stability: gp_base::tool::Stability::Stable,
    title: "Coordinates from a bearing and distance",
    summary: "The coordinates of a point from a known point, a bearing or azimuth, and a horizontal distance (a radial sideshot).",
    aliases: &["COGO forward", "traverse point", "radial sideshot"],
    keywords: &["forward", "sideshot", "bearing", "distance", "COGO"],
    inputs: &[
        len("northing", "From northing", "Like 1000.000 ft")
            .required()
            .core(),
        len("easting", "From easting", "Like 1000.000 ft")
            .required()
            .core(),
        Field::new(
            "direction",
            "Bearing or azimuth",
            "Like N 45°00'00\" E, S44-30-00W, or 224.5",
            Kind::Text { max_len: 32 },
        )
        .required()
        .core(),
        len("distance", "Horizontal distance", "Like 141.421 ft")
            .required()
            .core(),
    ],
    outputs: &[
        len_out("northing", "Northing", "Of the new point"),
        len_out("easting", "Easting", "Of the new point"),
    ],
    errors: &[ErrorCode::UnitMismatch],
    warnings: &["LEGACY_UNIT", "UNIT_ASSUMED"],
    when_to_use: "Use this when you know a point on a plane grid and have a bearing or azimuth and a horizontal distance from it: a radial sideshot from an instrument setup, the next corner of a deed or traverse course, or a point to stake from a design bearing and distance. Chain it course by course to rebuild a traverse or deed plot from its calls, one point at a time, in feet or meters.",
    limitations: "The distance must be horizontal and on the grid: reduce a slope distance first, and scale a ground distance by the combined factor. The bearing is taken as a grid bearing, so a true or magnetic bearing needs its convergence or declination applied first.",
    model: "N2 = N1 + d·cos(az), E2 = E1 + d·sin(az)",
    accuracy: "Exact for plane coordinates",
    references: &[GHILANI],
    examples: &[Example {
        id: "primary",
        title: "N 45° E for 141.421 ft from (1,000, 1,000)",
        input: r#"{"northing":1000,"easting":1000,"direction":"N 45°00'00\" E","distance":141.421356237}"#,
        source: "Inverse of the add-survey-suite inverse scenario",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "vector-diagram",
        map: &[("northing", "northing"), ("easting", "easting")],
    }],
    related: &[
        Related {
            id: "survey.cogo.inverse",
            reason: "inverse",
        },
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "next",
        },
        Related {
            id: "survey.cogo.offset-shot",
            reason: "alternative",
        },
    ],
    sentence: "The new point is at northing {northing}, easting {easting}.",
    limits: &[("batchRows", 10_000)],
    run: run_forward,
    ..ToolDef::BLANK
};

fn run_forward(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let n = ctx.req_quantity("northing")?;
    let e = ctx.req_quantity("easting")?;
    let d = ctx.req_quantity("distance")?;
    let u = common_unit(&[("/northing", n), ("/easting", e), ("/distance", d)])?;
    let dir = ctx.text("direction")?.expect("required");
    let az = direction::parse(&dir).map_err(|m| ToolError::invalid("/direction", m))?;
    let (n2, e2) = forward_point(n.to(u), e.to(u), az, d.to(u));
    Ok(Json::obj([
        (
            "northing",
            ctx.emit("northing", Q { value: n2, unit: u }, u),
        ),
        ("easting", ctx.emit("easting", Q { value: e2, unit: u }, u)),
    ]))
}

pub(crate) fn forward_point(
    northing: f64,
    easting: f64,
    azimuth: f64,
    distance: f64,
) -> (f64, f64) {
    let angle = azimuth.to_radians();
    (
        northing + distance * cos(angle),
        easting + distance * sin(angle),
    )
}

// ---------------------------------------------------------------- traverse

const COURSE: &[Field] = &[
    Field::new(
        "direction",
        "Bearing or azimuth",
        "Like N 45°30'15\" E or 90",
        Kind::Text { max_len: 32 },
    )
    .required(),
    len(
        "distance",
        "Distance",
        "Horizontal distance, like 300.00 ft",
    )
    .required(),
];
const TRAVERSE_COURSES: Field = Field::new(
    "courses",
    "Courses",
    "Direction and distance for each leg, in order around the loop, like N 0°00'00\" E and 300 ft",
    Kind::List {
        items: COURSE,
        min: 2,
        max: 2000,
    },
)
.required()
.core();
const TRAVERSE_ADJUSTMENT: Field = Field::new(
    "adjustment",
    "Adjustment",
    "none, compass (Bowditch, default), transit, or crandall (bearings held)",
    Kind::Choice(&["none", "compass", "transit", "crandall"]),
)
.core();
const TRAVERSE_START_NORTHING: Field = len("start_northing", "Start northing", "Default 5000");
const TRAVERSE_START_EASTING: Field = len("start_easting", "Start easting", "Default 5000");
const TRAVERSE_INPUTS: &[Field] = &[
    TRAVERSE_COURSES,
    TRAVERSE_ADJUSTMENT,
    TRAVERSE_START_NORTHING,
    TRAVERSE_START_EASTING,
];
const TRAVERSE_METHOD_INPUTS: &[Field] = &[
    TRAVERSE_COURSES,
    TRAVERSE_START_NORTHING,
    TRAVERSE_START_EASTING,
];
const ADJUSTED: &[Field] = &[
    Field::new(
        "point",
        "Point",
        "1 is the start",
        Kind::Number { min: 1.0, max: 1e6 },
    )
    .precision(Precision::Decimals(0)),
    len_out("northing", "Northing", "Adjusted"),
    len_out("easting", "Easting", "Adjusted"),
    Field::new(
        "bearing",
        "Adjusted bearing",
        "Of the course ending here",
        Kind::Text { max_len: 24 },
    ),
    len_out("distance", "Adjusted distance", "Of the course ending here"),
];

pub static TRAVERSE: ToolDef = ToolDef {
    id: "survey.cogo.traverse-closure",
    stability: gp_base::tool::Stability::Stable,
    title: "Traverse closure and adjustment",
    summary: "Latitudes, departures, linear misclosure, and precision ratio for a closed loop traverse, adjusted by the compass (Bowditch), transit, or Crandall rule.",
    aliases: &[
        "traverse closure calculator",
        "traverse adjustment calculator",
    ],
    keywords: &[
        "traverse",
        "closure",
        "misclosure",
        "precision",
        "Bowditch",
        "compass rule",
        "transit rule",
        "Crandall rule",
        "latitudes",
        "departures",
    ],
    inputs: TRAVERSE_INPUTS,
    outputs: &[
        Field::new(
            "precision",
            "Precision",
            "1 : total length / misclosure",
            Kind::Text { max_len: 24 },
        ),
        len_out("misclosure", "Linear misclosure", "√(ΣLat² + ΣDep²)"),
        Field::new(
            "misclosure_bearing",
            "Misclosure direction",
            "Bearing of the error of closure",
            Kind::Text { max_len: 24 },
        ),
        Field::new(
            "sum_latitudes",
            "Σ latitudes",
            "Sum of north-south components",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .precision(Precision::Decimals(4)),
        Field::new(
            "sum_departures",
            "Σ departures",
            "Sum of east-west components",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .precision(Precision::Decimals(4)),
        len_out("total_length", "Total length", "Perimeter of the traverse"),
        Field::new(
            "precision_ratio",
            "Precision ratio",
            "Total length / misclosure (absent when the closure is perfect)",
            Kind::Number {
                min: 0.0,
                max: 1e18,
            },
        )
        .precision(Precision::Decimals(0))
        .optional(),
        Field::new("note", "Note", "Method notes", Kind::Text { max_len: 200 }).optional(),
        Field::new(
            "adjusted",
            "Adjusted points",
            "Coordinates, bearings, and distances after adjustment",
            Kind::List {
                items: ADJUSTED,
                min: 0,
                max: 2001,
            },
        )
        .optional(),
    ],
    errors: &[ErrorCode::UnitMismatch, ErrorCode::DegenerateGeometry],
    warnings: &[
        "PERFECT_CLOSURE",
        "LEGACY_UNIT",
        "UNIT_ASSUMED",
        "EXPERIMENTAL_TOOL",
    ],
    model: "Latitudes and departures; compass rule corrections ∝ course length; transit rule ∝ |latitude| and |departure|; Crandall rule holds every bearing and corrects distances only, by weighted least squares with weights ∝ 1/length",
    accuracy: "Exact arithmetic; the adjusted traverse closes to within 1e-9 of the unit",
    when_to_use: "Use this to close a loop traverse: it gives the latitudes and departures, the linear misclosure and its direction, the precision ratio, and the adjusted courses by the compass, transit, or Crandall rule, so you can see how good the fieldwork was before the coordinates are used.",
    limitations: "Adjustment distributes error by a rule rather than finding a blunder: a large misclosure usually means a mistake in a bearing or a distance, and the rule will spread it across every course. The three rules assume different error behavior, and the one to use is the one your specification names. Distances are treated as plane and level.",
    references: &[GHILANI],
    examples: &[Example {
        id: "primary",
        title: "A four-course loop",
        input: r#"{"courses":[{"direction":"0","distance":300.00},{"direction":"90","distance":400.02},{"direction":"180","distance":299.95},{"direction":"270.01","distance":400.00}]}"#,
        source: "add-survey-suite scenario: ΣLat 0.1198, ΣDep 0.0200, misclosure 0.1215, precision about 1:11,525",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "vector-diagram",
        map: &[("points", "adjusted")],
    }],
    related: &[
        Related {
            id: "survey.cogo.area-by-coordinates",
            reason: "next",
        },
        Related {
            id: "survey.reduction.combined-factor",
            reason: "next",
        },
        Related {
            id: "survey.land.deed-plot",
            reason: "alternative",
        },
    ],
    sentence: "The traverse precision is {precision}, with a misclosure of {misclosure} over {total_length}.{warn PERFECT_CLOSURE} The closure is perfect, which is unusual for field data.{/warn}",
    limits: &[("batchRows", 1_000)],
    run: run_traverse,
    ..ToolDef::BLANK
};

fn run_traverse(ctx: &mut Ctx) -> Result<Json, ToolError> {
    run_traverse_with(ctx, None)
}

fn run_traverse_with(ctx: &mut Ctx, fixed_method: Option<&'static str>) -> Result<Json, ToolError> {
    let rows: Vec<Map<String, Value>> = ctx.rows("courses")?;
    let mut legs = Vec::with_capacity(rows.len());
    let mut qs = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let dir = ctx
            .row_text("courses", i, row, "direction")?
            .expect("required");
        let az = direction::parse(&dir)
            .map_err(|m| ToolError::invalid(&format!("/courses/{i}/direction"), m))?;
        let d = ctx
            .row_quantity("courses", i, row, "distance")?
            .expect("required");
        qs.push(d);
        legs.push(az);
    }
    let pointers: Vec<String> = (0..qs.len())
        .map(|i| format!("/courses/{i}/distance"))
        .collect();
    let tagged: Vec<(&str, Q)> = pointers
        .iter()
        .map(String::as_str)
        .zip(qs.iter().copied())
        .collect();
    let u = common_unit(&tagged)?;
    let dists: Vec<f64> = qs.iter().map(|q| q.to(u)).collect();
    if dists.iter().any(|d| *d <= 0.0) {
        return Err(ToolError::invalid(
            "/courses",
            "Every course needs a positive distance.",
        ));
    }
    let lat: Vec<f64> = legs
        .iter()
        .zip(&dists)
        .map(|(az, d)| d * cos(az.to_radians()))
        .collect();
    let dep: Vec<f64> = legs
        .iter()
        .zip(&dists)
        .map(|(az, d)| d * sin(az.to_radians()))
        .collect();
    let (sl, sd): (f64, f64) = (lat.iter().sum(), dep.iter().sum());
    let total: f64 = dists.iter().sum();
    let mis = hypot(sl, sd);
    let perfect = mis <= 1e-12 * total;
    let q = |v: f64| Q { value: v, unit: u };
    let mut out: Vec<(&str, Json)> = Vec::new();
    let ratio = total / mis;
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |x: f64, d: u8| display::number(x, Precision::Decimals(d), fmt);
        ctx.step(
            "Sum of latitudes",
            "ΣL = Σ distance × cos(bearing)",
            format!("{} courses", lat.len()),
            format!("{} {}", n(sl, 4), u.symbol),
        );
        ctx.step(
            "Sum of departures",
            "ΣD = Σ distance × sin(bearing)",
            format!("{} courses", dep.len()),
            format!("{} {}", n(sd, 4), u.symbol),
        );
        ctx.step(
            "Error of closure",
            "e = √(ΣL² + ΣD²)",
            format!("√({}² + {}²)", n(sl, 4), n(sd, 4)),
            format!("{} {}", n(mis, 4), u.symbol),
        );
        ctx.step(
            "Precision",
            "precision = perimeter / error of closure",
            format!("{} {} / {} {}", n(total, 3), u.symbol, n(mis, 4), u.symbol),
            if perfect {
                "perfect".to_owned()
            } else {
                format!("1:{}", n(ratio, 0))
            },
        );
    }
    out.push((
        "precision",
        Json::str(if perfect {
            "perfect".to_owned()
        } else {
            format!(
                "1:{}",
                display::number(ratio, Precision::Decimals(0), ctx.options.format)
            )
        }),
    ));
    out.push(("misclosure", ctx.emit("misclosure", q(mis), u)));
    // The error of closure points from the true start to where the traverse ends.
    let mis_az = gp_base::angle::wrap_azimuth(atan2(sd, sl).to_degrees());
    out.push((
        "misclosure_bearing",
        Json::str(if perfect {
            "none".to_owned()
        } else {
            direction::bearing(mis_az, 0)
        }),
    ));
    out.push(("sum_latitudes", ctx.emit("sum_latitudes", q(sl), u)));
    out.push(("sum_departures", ctx.emit("sum_departures", q(sd), u)));
    out.push(("total_length", ctx.emit("total_length", q(total), u)));
    if perfect {
        ctx.warnings.push(Warning::new("PERFECT_CLOSURE", "The traverse closes exactly; the precision ratio is undefined and no adjustment is applied."));
    } else {
        out.push(("precision_ratio", Json::Num(ratio)));
    }
    let method = match fixed_method {
        Some(method) => method,
        None => ctx.choice("adjustment")?.unwrap_or("compass"),
    };
    if method == "transit" {
        out.push(("note", Json::str("Transit-rule corrections depend on the orientation of the coordinate axes; rotate the grid and the adjustment changes.")));
    }
    // Crandall: each correction lies along its own course, (cL, cD) = (L, D)·(L·k1 + D·k2)/S,
    // with k1 and k2 chosen so the corrections cancel ΣL and ΣD.
    let (mut k1, mut k2) = (0.0, 0.0);
    if method == "crandall" && !perfect {
        let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
        for i in 0..lat.len() {
            a += lat[i] * lat[i] / dists[i];
            b += lat[i] * dep[i] / dists[i];
            c += dep[i] * dep[i] / dists[i];
        }
        let det = a * c - b * b;
        if det <= 1e-12 * a.max(c) * a.max(c) {
            return Err(ToolError::new(
                ErrorCode::DegenerateGeometry,
                "The Crandall rule needs courses in at least two directions; use the compass rule for a traverse along one line.",
            )
            .at(if fixed_method.is_some() { "/courses" } else { "/adjustment" }));
        }
        k1 = (b * sd - c * sl) / det;
        k2 = (b * sl - a * sd) / det;
        out.push(("note", Json::str("The Crandall rule holds every bearing as measured and puts the whole correction into the distances.")));
    }
    if method != "none" {
        let (sum_abs_lat, sum_abs_dep): (f64, f64) = (
            lat.iter().map(|x| x.abs()).sum(),
            dep.iter().map(|x| x.abs()).sum(),
        );
        let n0 = ctx.quantity("start_northing")?.map_or(5000.0, |x| x.to(u));
        let e0 = ctx.quantity("start_easting")?.map_or(5000.0, |x| x.to(u));
        let (mut n, mut e) = (n0, e0);
        let mut rows_out = vec![Json::obj([
            ("point", Json::Num(1.0)),
            ("northing", ctx.emit("northing", q(n), u)),
            ("easting", ctx.emit("easting", q(e), u)),
        ])];
        for i in 0..lat.len() {
            let (cl, cd) = if perfect {
                (0.0, 0.0)
            } else if method == "crandall" {
                let w = (lat[i] * k1 + dep[i] * k2) / dists[i];
                (lat[i] * w, dep[i] * w)
            } else if method == "transit" {
                (
                    if sum_abs_lat == 0.0 {
                        0.0
                    } else {
                        -sl * lat[i].abs() / sum_abs_lat
                    },
                    if sum_abs_dep == 0.0 {
                        0.0
                    } else {
                        -sd * dep[i].abs() / sum_abs_dep
                    },
                )
            } else {
                (-sl * dists[i] / total, -sd * dists[i] / total)
            };
            let (al, ad) = (lat[i] + cl, dep[i] + cd);
            n += al;
            e += ad;
            // Close the last point onto the start exactly (removes round-off).
            if i + 1 == lat.len() {
                n = n0;
                e = e0;
            }
            let az = gp_base::angle::wrap_azimuth(atan2(ad, al).to_degrees());
            rows_out.push(Json::obj([
                ("point", Json::Num((i + 2) as f64)),
                ("northing", ctx.emit("northing", q(n), u)),
                ("easting", ctx.emit("easting", q(e), u)),
                ("bearing", Json::str(direction::bearing(az, 0))),
                ("distance", ctx.emit("distance", q(hypot(al, ad)), u)),
            ]));
        }
        out.push(("adjusted", Json::Arr(rows_out)));
    }
    Ok(Json::obj(out))
}

macro_rules! traverse_adjustment {
    ($name:ident, $run:ident, $slug:literal, $title:literal, $summary:literal,
     $aliases:expr, $keywords:expr, $method:literal, $model:literal,
     $when_to_use:literal, $limitations:literal, $example_title:literal,
     $example:literal, $source:literal, $sentence:literal, $stability:expr,
     $warnings:expr, $related:expr) => {
        pub static $name: ToolDef = ToolDef {
            id: concat!("survey.cogo.", $slug),
            title: $title,
            summary: $summary,
            aliases: $aliases,
            keywords: $keywords,
            inputs: TRAVERSE_METHOD_INPUTS,
            outputs: TRAVERSE.outputs,
            errors: TRAVERSE.errors,
            warnings: $warnings,
            model: $model,
            accuracy: TRAVERSE.accuracy,
            when_to_use: $when_to_use,
            limitations: $limitations,
            references: TRAVERSE.references,
            examples: &[Example {
                id: "primary",
                title: $example_title,
                input: $example,
                source: $source,
            }],
            primary_example: "primary",
            visualization: TRAVERSE.visualization,
            related: $related,
            stability: $stability,
            sentence: $sentence,
            limits: TRAVERSE.limits,
            run: $run,
            ..ToolDef::BLANK
        };

        fn $run(ctx: &mut Ctx) -> Result<Json, ToolError> {
            run_traverse_with(ctx, Some($method))
        }
    };
}

traverse_adjustment!(
    BOWDITCH,
    run_bowditch,
    "bowditch",
    "Bowditch traverse adjustment",
    "Adjusts a closed traverse by distributing latitude and departure misclosure in proportion to each course length.",
    &[
        "Bowditch adjustment",
        "compass rule",
        "compass rule traverse"
    ],
    &[
        "traverse",
        "Bowditch",
        "compass rule",
        "latitude",
        "departure",
        "closure"
    ],
    "compass",
    "Compass (Bowditch) rule: each latitude and departure correction is proportional to course length",
    "Use the Bowditch adjustment when the governing survey specification calls for the compass rule, or when angles and distances were observed with roughly comparable relative precision. It is the common hand-computation rule for a closed plane traverse: inspect the unadjusted misclosure and precision first, then distribute that error by course length and carry the adjusted coordinates from the entered starting point.",
    "The compass rule is a conventional balancing method, not a way to find or repair a blunder. It assumes the selected rule is appropriate for the observations and spreads the closure error through every course. Directions and distances must already be reduced to one plane grid or local ground system, and all distances must use one linear unit. Legal boundary decisions still require the survey record and professional judgment.",
    "University of Memphis five-course compass adjustment",
    r#"{"courses":[{"direction":"S 6-15 W","distance":189.53},{"direction":"S 29-38 E","distance":175.18},{"direction":"N 81-18 W","distance":197.78},{"direction":"N 12-24 W","distance":142.39},{"direction":"N 42-59 E","distance":234.58}],"start_northing":0,"start_easting":0}"#,
    "University of Memphis CIVL 1112, Surveying - Traverse Calculations, page 4 balanced table",
    "The Bowditch-adjusted traverse closes at its start after a misclosure of {misclosure} over {total_length}.",
    gp_base::tool::Stability::Stable,
    &["PERFECT_CLOSURE", "LEGACY_UNIT", "UNIT_ASSUMED"],
    &[
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "parent"
        },
        Related {
            id: "survey.cogo.transit",
            reason: "alternative"
        },
        Related {
            id: "survey.cogo.crandall",
            reason: "alternative"
        },
    ]
);

traverse_adjustment!(
    TRANSIT,
    run_transit,
    "transit",
    "Transit-rule traverse adjustment",
    "Adjusts a closed traverse directly by distributing latitude and departure misclosure in proportion to the corresponding component magnitudes.",
    &["transit rule", "transit traverse adjustment"],
    &[
        "traverse",
        "transit rule",
        "latitude",
        "departure",
        "closure",
        "orientation"
    ],
    "transit",
    "Transit rule: latitude corrections are proportional to |latitude| and departure corrections to |departure|",
    "Use the transit rule when the governing survey specification calls for it and angular observations are treated as more precise than distances. The operation reports the same closure evidence as the general traverse tool, fixes the adjustment method so it cannot be selected incorrectly, and carries the adjusted coordinates from the entered starting point.",
    "Transit-rule corrections depend on the orientation of the coordinate axes; rotating the same measured traverse changes how its latitude and departure corrections are divided. This is a conventional balance, not a blunder detector or a least-squares adjustment. All courses must already be horizontal plane distances in one unit and directions referenced to one grid or assumed north.",
    "Four-course transit adjustment",
    r#"{"courses":[{"direction":"45","distance":1000},{"direction":"135","distance":1000},{"direction":"225","distance":999.7},{"direction":"315.01","distance":1000.2}]}"#,
    "add-survey-suite transit-rule scenario",
    "The transit-rule adjustment closes at its start after a misclosure of {misclosure} over {total_length}.",
    gp_base::tool::Stability::Experimental,
    &[
        "PERFECT_CLOSURE",
        "LEGACY_UNIT",
        "UNIT_ASSUMED",
        "EXPERIMENTAL_TOOL"
    ],
    &[
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "parent"
        },
        Related {
            id: "survey.cogo.bowditch",
            reason: "alternative"
        },
        Related {
            id: "survey.cogo.crandall",
            reason: "alternative"
        },
    ]
);

traverse_adjustment!(
    CRANDALL,
    run_crandall,
    "crandall",
    "Crandall-rule traverse adjustment",
    "Adjusts a closed traverse by holding every measured bearing and applying the closure correction through course distances only.",
    &[
        "Crandall rule",
        "Crandall traverse adjustment",
        "bearing-held traverse adjustment"
    ],
    &[
        "traverse",
        "Crandall rule",
        "bearing held",
        "distance correction",
        "closure"
    ],
    "crandall",
    "Crandall rule: bearings are held and distance corrections are solved by weighted least squares with weights proportional to 1/length",
    "Use the Crandall rule when the governing survey specification says to hold the measured bearings and place the entire correction into course distances. The operation reports the unadjusted closure and precision, solves the 2 × 2 distance-correction system, and carries the adjusted coordinates from the entered starting point without exposing an unrelated method selector.",
    "The Crandall rule needs courses in at least 2 directions; a traverse along one line is degenerate. It assumes the bearings should be held and does not identify blunders or replace a full network least-squares adjustment. Distances must already be horizontal plane values in one unit, and all bearings must use the same grid or assumed north reference.",
    "Six-course bearing-held adjustment",
    r#"{"courses":[{"direction":"15","distance":120},{"direction":"75","distance":95},{"direction":"130","distance":140},{"direction":"200","distance":180},{"direction":"260","distance":90},{"direction":"320","distance":110}]}"#,
    "add-survey-suite Crandall-rule requirement",
    "The Crandall adjustment holds every bearing and closes at its start after a misclosure of {misclosure} over {total_length}.",
    gp_base::tool::Stability::Experimental,
    &[
        "PERFECT_CLOSURE",
        "LEGACY_UNIT",
        "UNIT_ASSUMED",
        "EXPERIMENTAL_TOOL"
    ],
    &[
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "parent"
        },
        Related {
            id: "survey.cogo.bowditch",
            reason: "alternative"
        },
        Related {
            id: "survey.cogo.transit",
            reason: "alternative"
        },
    ]
);

// ---------------------------------------------------------------- area

const VERTEX: &[Field] = &[
    len("northing", "Northing", "Like 0").required(),
    len("easting", "Easting", "Like 100").required(),
];

pub static AREA: ToolDef = ToolDef {
    id: "survey.cogo.area-by-coordinates",
    stability: gp_base::tool::Stability::Stable,
    title: "Area by coordinates (acreage)",
    summary: "The area enclosed by plane-survey coordinates by the coordinate (shoelace) method, in square units, acres, and hectares, with the perimeter.",
    aliases: &[
        "acreage calculator",
        "area from coordinates",
        "shoelace area",
    ],
    keywords: &[
        "area",
        "acreage",
        "acres",
        "hectares",
        "shoelace",
        "parcel",
        "coordinates",
    ],
    inputs: &[Field::new(
        "points",
        "Points",
        "Northing and easting of each corner, in order, like 0, 0",
        Kind::List {
            items: VERTEX,
            min: 3,
            max: 100_000,
        },
    )
    .required()
    .core()],
    outputs: &[
        Field::new(
            "acres",
            "Area (acres)",
            "US survey acres when the coordinates are in US survey feet",
            Kind::Quantity {
                q: QT::Area,
                unit: "ac",
            },
        )
        .precision(Precision::Decimals(4)),
        Field::new(
            "area",
            "Area",
            "In the square of the coordinate unit",
            Kind::Quantity {
                q: QT::Area,
                unit: "ft2",
            },
        )
        .precision(Precision::Decimals(2)),
        Field::new(
            "hectares",
            "Area (hectares)",
            "Hectares",
            Kind::Quantity {
                q: QT::Area,
                unit: "ha",
            },
        )
        .precision(Precision::Decimals(4)),
        len_out("perimeter", "Perimeter", "Total boundary length"),
        Field::new(
            "orientation",
            "Orientation",
            "clockwise or counterclockwise",
            Kind::Text { max_len: 20 },
        ),
    ],
    errors: &[ErrorCode::UnitMismatch, ErrorCode::DegenerateGeometry],
    warnings: &["LEGACY_UNIT", "UNIT_ASSUMED", "EXPERIMENTAL_TOOL"],
    model: "Coordinate (shoelace) method on plane coordinates",
    accuracy: "Exact for plane coordinates; for latitude and longitude use a geodesic area tool",
    when_to_use: "Use this when you have plane survey coordinates for a parcel or a figure and need the area it encloses: the coordinate, or shoelace, method with the perimeter beside it, in square units, acres, and hectares. It is the standard way to take an area from a closed traverse or a plotted deed.",
    limitations: "The coordinates must be plane — State Plane, UTM, or a local grid — because the method is plane geometry; latitude and longitude need a geodesic area tool instead. A grid area is not a ground area until the combined factor is applied, and the figure has to close: points listed out of order enclose a different shape.",
    references: &[GHILANI],
    examples: &[Example {
        id: "primary",
        title: "A 100 × 50 ft rectangle",
        input: r#"{"points":[{"northing":0,"easting":0},{"northing":0,"easting":100},{"northing":50,"easting":100},{"northing":50,"easting":0}]}"#,
        source: "add-survey-suite scenario: 5,000 ft², 0.1148 ac",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "vector-diagram",
        map: &[("value", "area")],
    }],
    related: &[
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "parent",
        },
        Related {
            id: "survey.land.deed-plot",
            reason: "alternative",
        },
        Related {
            id: "survey.reduction.combined-factor",
            reason: "next",
        },
    ],
    sentence: "The area is {acres} ({area}), with a perimeter of {perimeter}.",
    limits: &[("batchRows", 1_000)],
    run: run_area,
    ..ToolDef::BLANK
};

fn run_area(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let rows = ctx.rows("points")?;
    let mut pts = Vec::new();
    let mut tagged = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let n = ctx
            .row_quantity("points", i, r, "northing")?
            .expect("required");
        let e = ctx
            .row_quantity("points", i, r, "easting")?
            .expect("required");
        tagged.push(n);
        tagged.push(e);
        pts.push((n, e));
    }
    let ptrs: Vec<String> = (0..tagged.len())
        .map(|k| {
            format!(
                "/points/{}/{}",
                k / 2,
                if k % 2 == 0 { "northing" } else { "easting" }
            )
        })
        .collect();
    let u = common_unit(
        &ptrs
            .iter()
            .map(String::as_str)
            .zip(tagged.iter().copied())
            .collect::<Vec<_>>(),
    )?;
    let xy: Vec<(f64, f64)> = pts.iter().map(|(n, e)| (e.to(u), n.to(u))).collect();
    // Shoelace about the first vertex to keep large coordinates from losing digits.
    let (x0, y0) = xy[0];
    let mut twice = 0.0;
    let mut per = 0.0;
    for i in 0..xy.len() {
        let (a, b) = (xy[i], xy[(i + 1) % xy.len()]);
        twice += (a.0 - x0) * (b.1 - y0) - (b.0 - x0) * (a.1 - y0);
        per += hypot(b.0 - a.0, b.1 - a.1);
    }
    let area_u2 = twice.abs() / 2.0;
    if area_u2 == 0.0 {
        return Err(ToolError::new(
            ErrorCode::DegenerateGeometry,
            "The points enclose no area (they are collinear or repeated).",
        )
        .at("/points"));
    }
    // Square of the coordinate unit, in m², then report in the matching area units.
    let m = unit(QT::Length, "m");
    let to_m = Q {
        value: 1.0,
        unit: u,
    }
    .to(m);
    let area_m2 = area_u2 * to_m * to_m;
    let m2 = unit(QT::Area, "m2");
    let (area_unit, acre_unit) = match u.symbol {
        "ft" => ("ft2", "ac"),
        "ftUS" => ("ftUS2", "acUS"),
        "m" | "km" | "cm" | "mm" => ("m2", "ac"),
        _ => ("m2", "ac"),
    };
    let area_q = Q {
        value: area_m2,
        unit: m2,
    };
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |x: f64, d: u8| gp_base::display::number(x, Precision::Decimals(d), fmt);
        let acres = Q {
            value: area_m2,
            unit: m2,
        }
        .to(unit(QT::Area, acre_unit));
        ctx.step(
            "Twice the area",
            "2A = Σ (xᵢ − x₀)(yᵢ₊₁ − y₀) − (xᵢ₊₁ − x₀)(yᵢ − y₀)",
            format!(
                "the shoelace sum over {} corners, about the first",
                xy.len()
            ),
            format!("{} {}²", n(twice.abs(), 3), u.symbol),
        );
        ctx.step(
            "Area",
            "A = |2A| / 2",
            format!("{} {}² / 2", n(twice.abs(), 3), u.symbol),
            format!("{} {}²", n(area_u2, 3), u.symbol),
        );
        ctx.step(
            "In acres",
            "acres = A converted from the coordinate unit",
            format!("{} {}²", n(area_u2, 3), u.symbol),
            format!("{} {}", n(acres, 4), acre_unit),
        );
    }
    Ok(Json::obj([
        (
            "acres",
            ctx.emit("acres", area_q, unit(QT::Area, acre_unit)),
        ),
        ("area", ctx.emit("area", area_q, unit(QT::Area, area_unit))),
        (
            "hectares",
            ctx.emit("hectares", area_q, unit(QT::Area, "ha")),
        ),
        (
            "perimeter",
            ctx.emit(
                "perimeter",
                Q {
                    value: per,
                    unit: u,
                },
                u,
            ),
        ),
        (
            "orientation",
            Json::str(if twice > 0.0 {
                "counterclockwise"
            } else {
                "clockwise"
            }),
        ),
    ]))
}

// ---------------------------------------------------------------- stations

/// The largest station magnitude read: 10,000,000+00, about 190,000 miles of
/// alignment in feet. Past it a station has no digits left for the interval
/// arithmetic: at 1e300 adding a 50 ft interval changes nothing, and the
/// curve tools' station loops never advanced.
const STATION_MAX: f64 = 1e9;

/// Reads a station: `12+34.56`, `1+234.567`, or a plain number (in `u`).
pub(crate) fn station(ctx: &mut Ctx, name: &str) -> Result<Option<f64>, ToolError> {
    let v = station_value(ctx, name)?;
    if v.is_some_and(|x| x.abs() > STATION_MAX) {
        return Err(ToolError::invalid(
            &format!("/{name}"),
            "A station is within 10,000,000+00 of zero, either way.",
        ));
    }
    Ok(v)
}

fn station_value(ctx: &mut Ctx, name: &str) -> Result<Option<f64>, ToolError> {
    match ctx.raw(name).cloned() {
        None => Ok(None),
        Some(Value::Number(n)) => Ok(n.as_f64().filter(|x| x.is_finite())),
        Some(Value::String(s)) => {
            let t = s.trim();
            let parse = |x: &str| x.trim().parse::<f64>().ok();
            let v = match t.split_once('+') {
                Some((a, b)) => {
                    let (a, b) = (parse(a), parse(b));
                    match (a, b) {
                        (Some(a), Some(b)) if a.fract() == 0.0 && b >= 0.0 => {
                            let digits = t
                                .split_once('+')
                                .map(|(_, r)| r.split('.').next().unwrap_or("").len())
                                .unwrap_or(2);
                            Some(a * 10f64.powi(digits as i32) + b)
                        }
                        _ => None,
                    }
                }
                None => parse(t),
            };
            v.filter(|x| x.is_finite()).map(Some).ok_or_else(|| {
                ToolError::invalid(
                    &format!("/{name}"),
                    format!("\"{s}\" is not a station like 10+00 or 1+234.567."),
                )
            })
        }
        Some(_) => Err(ToolError::invalid(
            &format!("/{name}"),
            "A station is text like 10+00 or a number.",
        )),
    }
}

/// Formats a station: `12+34.56` (per 100 units, feet) or `1+234.567` (per 1,000, meters).
pub(crate) fn fmt_station(v: f64, metric: bool) -> String {
    let (per, dec) = if metric { (1000.0, 3) } else { (100.0, 2) };
    let neg = v < 0.0;
    let a = v.abs();
    let scale = 10f64.powi(dec);
    let total = (a * scale).round();
    let whole = (total / (per * scale)).floor();
    let rest = (total - whole * per * scale) / scale;
    let width = if metric { 7 } else { 5 };
    format!(
        "{}{}+{:0width$.prec$}",
        if neg { "-" } else { "" },
        whole,
        rest,
        width = width,
        prec = dec as usize
    )
}

pub(crate) fn is_metric(u: &Unit) -> bool {
    matches!(u.symbol, "m" | "km" | "cm" | "mm")
}

// ---------------------------------------------------------------- circular curve

const CURVE_ELEMENTS: [&str; 9] = [
    "radius",
    "delta",
    "tangent",
    "length",
    "chord",
    "external",
    "middle_ordinate",
    "degree",
    "degree_chord",
];

pub static CIRCULAR_CURVE: ToolDef = ToolDef {
    id: "survey.curves.circular-curve",
    stability: gp_base::tool::Stability::Stable,
    title: "Horizontal circular curve",
    summary: "All elements of a simple circular curve (radius, deflection, tangent, length, chord, external, middle ordinate, degree of curve) from any two, with PC and PT stations.",
    aliases: &["horizontal curve calculator", "curve table"],
    keywords: &[
        "horizontal curve",
        "radius",
        "tangent",
        "chord",
        "external",
        "middle ordinate",
        "PC",
        "PT",
        "stationing",
    ],
    inputs: &[
        len("radius", "Radius R", "Like 500 ft").core(),
        Field::new(
            "delta",
            "Deflection Δ",
            "Like 30°00'00\" or 30 deg",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .core()
        .angle_range("unbounded"),
        len("tangent", "Tangent T", "Distance PI to PC, like 250 ft").core(),
        len("length", "Curve length L", "Along the arc, like 480 ft"),
        len("chord", "Long chord C", "PC to PT, like 470 ft"),
        len(
            "external",
            "External E",
            "PI to the curve midpoint, like 30 ft",
        ),
        len(
            "middle_ordinate",
            "Middle ordinate M",
            "Chord midpoint to the curve midpoint, like 28 ft",
        ),
        Field::new(
            "degree",
            "Degree of curve (arc)",
            "Per 100 ft of arc, like 11.4592 deg",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .angle_range("unbounded"),
        Field::new(
            "degree_chord",
            "Degree of curve (chord)",
            "Per 100 ft chord, like 15 deg (railroads and older highway plans)",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .angle_range("unbounded"),
        Field::new(
            "pi_station",
            "PI station",
            "Like 12+34.56",
            Kind::Text { max_len: 20 },
        )
        .core(),
    ],
    outputs: &[
        len_out("radius", "Radius R", "Radius"),
        Field::new(
            "delta",
            "Deflection Δ",
            "Central angle",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .precision(Precision::Decimals(6))
        .angle_range("unbounded"),
        len_out("tangent", "Tangent T", "PI to PC"),
        len_out("length", "Curve length L", "Along the arc, like 480 ft"),
        len_out("chord", "Long chord C", "PC to PT, like 470 ft"),
        len_out("external", "External E", "PI to curve midpoint"),
        len_out(
            "middle_ordinate",
            "Middle ordinate M",
            "Chord midpoint to curve midpoint",
        ),
        Field::new(
            "degree_arc",
            "Degree of curve (arc)",
            "Central angle per 100 ft of arc",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .precision(Precision::Decimals(4))
        .angle_range("unbounded"),
        Field::new(
            "degree_chord",
            "Degree of curve (chord)",
            "Central angle for a 100 ft chord",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .precision(Precision::Decimals(4))
        .angle_range("unbounded")
        .optional(),
        Field::new(
            "pc_station",
            "PC station",
            "Point of curvature",
            Kind::Text { max_len: 20 },
        )
        .optional(),
        Field::new(
            "pt_station",
            "PT station",
            "Point of tangency",
            Kind::Text { max_len: 20 },
        )
        .optional(),
    ],
    errors: &[ErrorCode::UnitMismatch],
    warnings: &[
        "AMBIGUOUS_INPUT",
        "LEGACY_UNIT",
        "UNIT_ASSUMED",
        "EXPERIMENTAL_TOOL",
    ],
    model: "T = R·tan(Δ/2), L = R·Δ, C = 2R·sin(Δ/2), E = R(sec(Δ/2) − 1), M = R(1 − cos(Δ/2)); D(arc) = 5,729.578/R ft, sin(D(chord)/2) = 50/R ft; PT station = PC + L along the arc",
    accuracy: "Exact; two given elements other than R and Δ are solved by bisection to 1e-15 relative",
    when_to_use: "Use this to work out a simple horizontal curve from whichever two elements you have: radius and deflection, tangent and degree of curve, chord and external, and so on. It returns every other element with the PC and PT stations, which is what staking and plan checking need.",
    limitations: "It describes one simple circular curve: no spiral transitions, no compound or reverse curves, and no superelevation or sight distance, which have their own tools and design tables. Both degree-of-curve definitions are given because the arc and chord definitions differ; use the one your agency's standard names.",
    references: &[GHILANI],
    examples: &[Example {
        id: "primary",
        title: "R = 500 ft, Δ = 30°",
        input: r#"{"radius":"500 ft","delta":"30 deg","pi_station":"12+34.56"}"#,
        source: "add-survey-suite scenario: T 133.975, L 261.799, C 258.819, E 17.638, M 17.037 ft",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "vector-diagram",
        map: &[("radius", "radius"), ("angle", "delta")],
    }],
    related: &[
        Related {
            id: "survey.curves.vertical-curve",
            reason: "next",
        },
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "next",
        },
        Related {
            id: "survey.earthwork.average-end-area",
            reason: "next",
        },
    ],
    sentence: "The curve has tangent {tangent}, length {length}, and long chord {chord}.",
    limits: &[("batchRows", 10_000)],
    run: run_circular,
    // "radius 500 ft delta 30": delta is a deflection angle in degrees.
    slots: &[
        Slot::new("radius", &["radius", "r"]),
        Slot::new("delta", &["delta", "deflection", "central", "intersection"]).range(0.0, 180.0),
        Slot::new("tangent", &["tangent", "t"]),
        Slot::new("length", &["length", "l", "arc"]),
        Slot::new("chord", &["chord", "c"]),
        Slot::new("external", &["external", "e"]),
        Slot::new("middle_ordinate", &["ordinate", "m"]),
        Slot::new("degree", &["degree", "d"]),
        Slot::new("degree_chord", &["dc"]),
        Slot::new("pi_station", &["pi", "station"]),
    ],
    ..ToolDef::BLANK
};

/// Element as a function of the half-angle θ = Δ/2, per unit radius.
fn element(name: &str, th: f64) -> f64 {
    match name {
        "tangent" => tan(th),
        "length" => 2.0 * th,
        "chord" => 2.0 * sin(th),
        // Written without cancellation, so tiny angles stay accurate.
        "external" => 2.0 * sin(th / 2.0) * sin(th / 2.0) / cos(th),
        _ => 2.0 * sin(th / 2.0) * sin(th / 2.0), // middle ordinate
    }
}

/// The radius in feet of a curve whose 100 ft arc turns `d` degrees.
fn radius_from_arc_degree(d: f64) -> f64 {
    (18_000.0 / core::f64::consts::PI) / d
}

/// The radius in feet of a curve whose 100 ft chord turns `d` degrees.
fn radius_from_chord_degree(d: f64) -> f64 {
    50.0 / sin(d.to_radians() / 2.0)
}

/// Degree of curve by the arc definition, for a radius in feet.
fn arc_degree(r_ft: f64) -> f64 {
    18_000.0 / core::f64::consts::PI / r_ft
}

/// Degree of curve by the chord definition, for a radius of 50 ft or more.
fn chord_degree(r_ft: f64) -> f64 {
    2.0 * asin(50.0 / r_ft).to_degrees()
}

pub static DEGREE_OF_CURVE: ToolDef = ToolDef {
    id: "survey.curves.degree-of-curve",
    stability: gp_base::tool::Stability::Stable,
    title: "Degree of curve converter",
    summary: "Converts between a radius and the degree of curve by the arc and chord definitions, in either direction.",
    aliases: &[
        "degree of curve calculator",
        "arc definition degree of curve",
        "chord definition degree of curve",
    ],
    keywords: &[
        "degree of curve",
        "arc definition",
        "chord definition",
        "highway curve",
        "railroad curve",
        "5729.58",
    ],
    inputs: &[
        CIRCULAR_CURVE.inputs[0],
        CIRCULAR_CURVE.inputs[7].core(),
        CIRCULAR_CURVE.inputs[8].core(),
    ],
    outputs: &[
        CIRCULAR_CURVE.outputs[7],
        CIRCULAR_CURVE.outputs[8],
        CIRCULAR_CURVE.outputs[0],
    ],
    errors: &[],
    warnings: &["LEGACY_UNIT", "UNIT_ASSUMED"],
    model: "Arc definition: D = 18,000 / (π·R), about 5,729.578 / R, the angle a 100 ft arc turns. Chord definition: sin(D/2) = 50 / R, the angle a 100 ft chord turns. R in feet (Ghilani & Wolf 2021, ch. 24)",
    accuracy: "Exact for each definition",
    when_to_use: "Use this when old plans, railroad work, or a highway standard give a curve by its degree and you need the radius, or the other way round. Enter the radius, or the degree of curve by the arc definition used on highways, or by the chord definition used on railroads. The tool returns the radius and both degrees, so you can see how far the two definitions differ for that curve.",
    limitations: "Both definitions are tied to a 100 ft arc or chord, so a metric radius is converted to feet first and the degree is still per 100 ft. The chord definition has no value for a radius under 50 ft. The two definitions agree closely on flat curves and drift apart on sharp ones, so know which one your plans use. It does not compute tangents, lengths, or stations.",
    references: CIRCULAR_CURVE.references,
    examples: &[Example {
        id: "primary",
        title: "A 4° curve by the arc definition",
        input: r#"{"degree":"4"}"#,
        source: "OpenExamPrep FE Civil Guide 2026, Horizontal Curves: R = 5,729.58 / D",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.curves.circular-curve",
            reason: "parent",
        },
        Related {
            id: "survey.curves.curve-stationing",
            reason: "next",
        },
        Related {
            id: "survey.curves.curve-layout",
            reason: "next",
        },
    ],
    sentence: "A radius of {radius} is a {degree_arc} curve by the arc definition.",
    limits: &[("batchRows", 10_000)],
    run: run_degree_of_curve,
    ..ToolDef::BLANK
};

fn run_degree_of_curve(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let radius = ctx.quantity("radius")?;
    let arc = gp_geo::point::plain_angle(ctx, "degree")?;
    let chord = gp_geo::point::plain_angle(ctx, "degree_chord")?;
    let ft = unit(QT::Length, "ft");
    let u = radius.map_or(ft, |q| q.unit);
    let in_range = |d: f64, field: &str| {
        if d <= 0.0 || d >= 180.0 {
            return Err(ToolError::invalid(
                field,
                "The degree of curve must be between 0° and 180°.",
            ));
        }
        Ok(d)
    };
    let r_ft = match (radius, arc, chord) {
        (Some(r), None, None) => {
            if r.value <= 0.0 {
                return Err(ToolError::invalid(
                    "/radius",
                    "The radius must be positive.",
                ));
            }
            r.to(ft)
        }
        (None, Some(d), None) => radius_from_arc_degree(in_range(d, "/degree")?),
        (None, None, Some(d)) => radius_from_chord_degree(in_range(d, "/degree_chord")?),
        _ => {
            return Err(ToolError::invalid(
                "/radius",
                "Give the radius, or one degree of curve, and nothing else.",
            ));
        }
    };
    let mut out = vec![("degree_arc", ctx.out("degree_arc", deg(arc_degree(r_ft))))];
    if r_ft >= 50.0 {
        out.push((
            "degree_chord",
            ctx.out("degree_chord", deg(chord_degree(r_ft))),
        ));
    }
    out.push((
        "radius",
        ctx.emit(
            "radius",
            Q {
                value: r_ft,
                unit: ft,
            },
            u,
        ),
    ));
    Ok(Json::obj(out))
}

pub static CURVE_STATIONING: ToolDef = ToolDef {
    id: "survey.curves.curve-stationing",
    stability: gp_base::tool::Stability::Stable,
    title: "Curve stationing (PC and PT)",
    summary: "The PC and PT stations of a circular curve from the PI station and any two curve elements, with the tangent and curve length that set them.",
    aliases: &[
        "curve stationing calculator",
        "PC and PT stations",
        "station of PC from PI",
    ],
    keywords: &[
        "stationing",
        "PC",
        "PT",
        "PI",
        "point of curvature",
        "point of tangency",
        "tangent",
        "curve length",
    ],
    inputs: &[
        CIRCULAR_CURVE.inputs[9].required().core(),
        CIRCULAR_CURVE.inputs[0],
        CIRCULAR_CURVE.inputs[1],
        CIRCULAR_CURVE.inputs[2],
        CIRCULAR_CURVE.inputs[3],
        CIRCULAR_CURVE.inputs[4],
        CIRCULAR_CURVE.inputs[5],
        CIRCULAR_CURVE.inputs[6],
        CIRCULAR_CURVE.inputs[7],
        CIRCULAR_CURVE.inputs[8],
    ],
    outputs: &[
        Field::new(
            "pc_station",
            "PC station",
            "PI station − tangent",
            Kind::Text { max_len: 24 },
        ),
        Field::new(
            "pt_station",
            "PT station",
            "PC station + curve length",
            Kind::Text { max_len: 24 },
        ),
        CIRCULAR_CURVE.outputs[2],
        CIRCULAR_CURVE.outputs[3],
        CIRCULAR_CURVE.outputs[0],
        CIRCULAR_CURVE.outputs[1],
    ],
    errors: CIRCULAR_CURVE.errors,
    warnings: &["AMBIGUOUS_INPUT", "LEGACY_UNIT", "UNIT_ASSUMED"],
    model: "PC station = PI station − T and PT station = PC station + L, with T = R·tan(Δ/2) and L = R·Δ in radians (Ghilani & Wolf 2021, ch. 24)",
    accuracy: "Exact for the geometry; stations are rounded to 0.01 ft or 0.001 m",
    when_to_use: "Use this to station a horizontal curve once the PI is fixed on the alignment. Enter the PI station and any two curve elements, most often the radius and the deflection angle. The tool returns the station where the curve begins and where it ends, with the tangent and curve length it used, ready for stakeout notes or for stationing the next tangent.",
    limitations: "Stationing runs along the arc, so the PT station is not the PI station plus the tangent; the difference is the usual station equation at the PI. The curve is one simple circular arc, without spirals or compounding. Stations before 0+00 are written with a minus sign. It does not list stations along the curve; the curve layout tool does that.",
    references: CIRCULAR_CURVE.references,
    examples: &[Example {
        id: "primary",
        title: "R 1,432.40 ft, Δ 24°, PI at 62+17.08",
        input: r#"{"pi_station":"62+17.08","radius":"1432.4 ft","delta":"24 deg"}"#,
        source: "Arithmetic on the circular-curve relations: T 304.47 ft, L 600.00 ft",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.curves.circular-curve",
            reason: "parent",
        },
        Related {
            id: "survey.curves.curve-layout",
            reason: "next",
        },
        Related {
            id: "survey.curves.degree-of-curve",
            reason: "alternative",
        },
    ],
    sentence: "The curve begins at PC {pc_station} and ends at PT {pt_station}.",
    limits: &[("batchRows", 10_000)],
    run: run_curve_stationing,
    ..ToolDef::BLANK
};

fn run_curve_stationing(ctx: &mut Ctx) -> Result<Json, ToolError> {
    circular(ctx, true)
}

fn run_circular(ctx: &mut Ctx) -> Result<Json, ToolError> {
    circular(ctx, false)
}

/// Solves a circular curve from two elements. With `stationing`, the PI
/// station is required and the result leads with the PC and PT stations.
fn circular(ctx: &mut Ctx, stationing: bool) -> Result<Json, ToolError> {
    let given: Vec<&str> = CURVE_ELEMENTS
        .iter()
        .copied()
        .filter(|n| ctx.is_set(n))
        .collect();
    // R and each degree of curve fix the same element, the radius.
    let radii = given
        .iter()
        .filter(|n| matches!(**n, "radius" | "degree" | "degree_chord"))
        .count();
    if given.len() != 2 || radii > 1 {
        return Err(ToolError::invalid(
            "/radius",
            "Give exactly two independent elements, such as R and Δ, or T and L. More than two can be inconsistent.",
        ));
    }
    let mut lens: Vec<(&str, Q)> = Vec::new();
    for n in given
        .iter()
        .filter(|n| !matches!(**n, "delta" | "degree" | "degree_chord"))
    {
        lens.push((*n, ctx.req_quantity(n)?));
    }
    let u = if lens.is_empty() {
        unit(QT::Length, "ft")
    } else {
        common_unit(&lens)?
    };
    let get = |n: &str| lens.iter().find(|(k, _)| *k == n).map(|(_, q)| q.to(u));
    let ft = unit(QT::Length, "ft");
    let to_ft = Q {
        value: 1.0,
        unit: u,
    }
    .to(ft);
    let mut r = get("radius");
    if let Some(d) = gp_geo::point::plain_angle(ctx, "degree")? {
        if d <= 0.0 || d >= 180.0 {
            return Err(ToolError::invalid(
                "/degree",
                "The degree of curve must be between 0° and 180°.",
            ));
        }
        r = Some(radius_from_arc_degree(d) / to_ft);
    }
    if let Some(d) = gp_geo::point::plain_angle(ctx, "degree_chord")? {
        if d <= 0.0 || d >= 180.0 {
            return Err(ToolError::invalid(
                "/degree_chord",
                "The degree of curve must be between 0° and 180°.",
            ));
        }
        r = Some(radius_from_chord_degree(d) / to_ft);
    }
    let delta = gp_geo::point::plain_angle(ctx, "delta")?.map(f64::to_radians);
    if let Some(d) = delta
        && (d <= 0.0 || d >= core::f64::consts::TAU)
    {
        return Err(ToolError::invalid(
            "/delta",
            "The deflection must be between 0° and 360°.",
        ));
    }
    let others: Vec<(&str, f64)> = lens
        .iter()
        .filter(|(k, _)| *k != "radius")
        .map(|(k, q)| (*k, q.to(u)))
        .collect();
    // Point at the element that is not positive.
    let bad = others
        .iter()
        .find(|(_, v)| *v <= 0.0)
        .map(|(k, _)| *k)
        .or(r.filter(|r| *r <= 0.0).map(|_| "radius"));
    if let Some(bad) = bad {
        return Err(ToolError::invalid(
            &format!("/{bad}"),
            "Curve elements must be positive.",
        ));
    }
    let bad = || {
        ToolError::invalid(
            "/radius",
            "These two elements do not form a circular curve; check the values.",
        )
    };
    let (r, th) = match (r, delta) {
        (Some(r), Some(d)) => (r, d / 2.0),
        (Some(r), None) => {
            let (k, v) = others[0];
            let x = v / r;
            let th = match k {
                "tangent" => atan(x),
                "length" => x / 2.0,
                "chord" if x <= 2.0 => asin(x / 2.0),
                "external" => acos(1.0 / (1.0 + x)),
                "middle_ordinate" if x < 1.0 => acos(1.0 - x),
                _ => return Err(bad()),
            };
            (r, th)
        }
        (None, Some(d)) => {
            let (k, v) = others[0];
            (v / element(k, d / 2.0), d / 2.0)
        }
        (None, None) => {
            let ((ka, va), (kb, vb)) = (others[0], others[1]);
            // Solve element(a)/element(b) = va/vb for the half-angle. Most
            // ratios are monotonic, but tangent over middle ordinate is not,
            // so scan (0°, 90°) for every sign change and bisect each one.
            let f = |th: f64| element(ka, th) / element(kb, th) - va / vb;
            let n = 720;
            let edge = 1e-7;
            let at = |i: usize| {
                (core::f64::consts::FRAC_PI_2 * i as f64 / n as f64)
                    .clamp(edge, core::f64::consts::FRAC_PI_2 - edge)
            };
            let mut roots = Vec::new();
            for i in 0..n {
                let (mut lo, mut hi) = (at(i), at(i + 1));
                if (f(lo) < 0.0) == (f(hi) < 0.0) {
                    continue;
                }
                let rising = f(hi) > f(lo);
                for _ in 0..100 {
                    let mid = (lo + hi) / 2.0;
                    if (f(mid) < 0.0) == rising {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                roots.push((lo + hi) / 2.0);
            }
            let Some(&th) = roots.first() else {
                return Err(bad());
            };
            if let Some(&other) = roots.get(1) {
                ctx.warnings.push(Warning::new(
                    "AMBIGUOUS_INPUT",
                    format!(
                        "Two curves fit these elements; this is the one with Δ = {:.4}°. The other has Δ = {:.4}°.",
                        (2.0 * th).to_degrees(),
                        (2.0 * other).to_degrees()
                    ),
                ));
            }
            (va / element(ka, th), th)
        }
    };
    let q = |v: f64| Q { value: v, unit: u };
    let r_ft = r * to_ft;
    if stationing {
        let pi = station(ctx, "pi_station")?.expect("required");
        let metric = is_metric(u);
        let pc = pi - r * tan(th);
        return Ok(Json::obj(vec![
            ("pc_station", Json::str(fmt_station(pc, metric))),
            (
                "pt_station",
                Json::str(fmt_station(pc + 2.0 * r * th, metric)),
            ),
            ("tangent", ctx.emit("tangent", q(r * tan(th)), u)),
            ("length", ctx.emit("length", q(2.0 * r * th), u)),
            ("radius", ctx.emit("radius", q(r), u)),
            ("delta", ctx.out("delta", deg((2.0 * th).to_degrees()))),
        ]));
    }
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |x: f64, d: u8| gp_base::display::number(x, Precision::Decimals(d), fmt);
        let delta_deg = (2.0 * th).to_degrees();
        ctx.step(
            "Radius",
            "R = the radius the two given elements fix",
            format!("from {}", given.join(" and ")),
            format!("{} {}", n(r, 3), u.symbol),
        );
        ctx.step(
            "Tangent",
            "T = R × tan(Δ/2)",
            format!("{} {} × tan({}° / 2)", n(r, 3), u.symbol, n(delta_deg, 4)),
            format!("{} {}", n(r * tan(th), 3), u.symbol),
        );
        ctx.step(
            "Curve length",
            "L = R × Δ in radians",
            format!("{} {} × {} rad", n(r, 3), u.symbol, n(2.0 * th, 6)),
            format!("{} {}", n(2.0 * r * th, 3), u.symbol),
        );
    }
    let mut out = vec![
        ("radius", ctx.emit("radius", q(r), u)),
        ("delta", ctx.out("delta", deg((2.0 * th).to_degrees()))),
        ("tangent", ctx.emit("tangent", q(r * tan(th)), u)),
        ("length", ctx.emit("length", q(2.0 * r * th), u)),
        ("chord", ctx.emit("chord", q(2.0 * r * sin(th)), u)),
        (
            "external",
            ctx.emit("external", q(r * (1.0 / cos(th) - 1.0)), u),
        ),
        (
            "middle_ordinate",
            ctx.emit("middle_ordinate", q(r * (1.0 - cos(th))), u),
        ),
        ("degree_arc", ctx.out("degree_arc", deg(arc_degree(r_ft)))),
    ];
    if r_ft >= 50.0 {
        out.push((
            "degree_chord",
            ctx.out("degree_chord", deg(chord_degree(r_ft))),
        ));
    }
    if let Some(pi) = station(ctx, "pi_station")? {
        let metric = is_metric(u);
        let pc = pi - r * tan(th);
        out.push(("pc_station", Json::str(fmt_station(pc, metric))));
        out.push((
            "pt_station",
            Json::str(fmt_station(pc + 2.0 * r * th, metric)),
        ));
    }
    Ok(Json::obj(out))
}

// ---------------------------------------------------------------- vertical curve

pub static VERTICAL_CURVE: ToolDef = ToolDef {
    id: "survey.curves.vertical-curve",
    stability: gp_base::tool::Stability::Stable,
    title: "Vertical curve",
    summary: "PVC and PVT stations and elevations, the high or low point, and the K value of a symmetric parabolic vertical curve.",
    aliases: &[
        "vertical curve calculator",
        "high point of a vertical curve",
        "K value",
    ],
    keywords: &[
        "vertical curve",
        "PVC",
        "PVI",
        "PVT",
        "grade",
        "high point",
        "low point",
        "K value",
        "crest",
        "sag",
    ],
    inputs: &[
        Field::new(
            "g1",
            "Incoming grade g1",
            "Percent, like +2",
            Kind::Number {
                min: -100.0,
                max: 100.0,
            },
        )
        .required()
        .core(),
        Field::new(
            "g2",
            "Outgoing grade g2",
            "Percent, like -3",
            Kind::Number {
                min: -100.0,
                max: 100.0,
            },
        )
        .required()
        .core(),
        len("length", "Curve length L", "Horizontal length, like 600 ft").core(),
        Field::new(
            "k",
            "K value",
            "Instead of L: length per percent of grade change, like 40 \u{2014} look your design speed up in AASHTO Green Book Table 3-34",
            Kind::Number { min: 0.0, max: 1e6 },
        ),
        Field::new(
            "pvi_station",
            "PVI station",
            "Like 10+00",
            Kind::Text { max_len: 20 },
        )
        .required()
        .core(),
        len("pvi_elevation", "PVI elevation", "Like 100.00 ft")
            .required()
            .core(),
    ],
    outputs: &[
        Field::new(
            "turning_station",
            "High or low point station",
            "Where the grade is zero, if inside the curve",
            Kind::Text { max_len: 20 },
        )
        .optional(),
        Field::new(
            "turning_elevation",
            "High or low point elevation",
            "Elevation there",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .precision(Precision::Decimals(2))
        .optional(),
        Field::new(
            "pvc_station",
            "PVC station",
            "Start of the curve",
            Kind::Text { max_len: 20 },
        ),
        Field::new(
            "pvc_elevation",
            "PVC elevation",
            "Start of the curve",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .precision(Precision::Decimals(2)),
        Field::new(
            "pvt_station",
            "PVT station",
            "End of the curve",
            Kind::Text { max_len: 20 },
        ),
        Field::new(
            "pvt_elevation",
            "PVT elevation",
            "End of the curve",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .precision(Precision::Decimals(2)),
        Field::new(
            "k",
            "K value",
            "L / |g2 − g1|, with grades in percent",
            Kind::Number { min: 0.0, max: 1e9 },
        )
        .precision(Precision::Significant(4)),
        Field::new(
            "curve_type",
            "Turning point",
            "high (crest curve) or low (sag curve)",
            Kind::Text { max_len: 8 },
        ),
        Field::new(
            "turning_note",
            "High or low point",
            "Explanation when none is inside the curve",
            Kind::Text { max_len: 120 },
        )
        .optional(),
    ],
    errors: &[ErrorCode::UnitMismatch],
    warnings: &["LEGACY_UNIT", "UNIT_ASSUMED", "EXPERIMENTAL_TOOL"],
    model: "Symmetric parabola: y(x) = y_PVC + g1·x + (g2 − g1)·x² / (2L)",
    accuracy: "Exact",
    when_to_use: "Use this on a profile where one grade meets another: it gives the PVC and PVT stations and elevations, the high or low point, and the K value that design tables are read with, for a symmetric parabolic curve.",
    limitations: "It is the geometry of a symmetric curve, not a design: sight distance, drainage, and comfort criteria come from the governing design manual and its tables, which this does not reproduce. When both grades run the same way there is no high or low point within the curve, which the result says rather than inventing one.",
    references: &[GHILANI, AASHTO_GREEN_BOOK],
    examples: &[Example {
        id: "primary",
        title: "A crest curve: +2% to −3% over 600 ft, PVI 10+00 at 100.00 ft",
        input: r#"{"g1":2,"g2":-3,"length":"600 ft","pvi_station":"10+00","pvi_elevation":"100 ft"}"#,
        source: "add-survey-suite scenario: PVC 7+00 at 94.00 ft; high point 9+40 at 96.40 ft; K = 120",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "profile-chart",
        map: &[("value", "pvc_elevation")],
    }],
    related: &[
        Related {
            id: "survey.curves.circular-curve",
            reason: "alternative",
        },
        Related {
            id: "survey.earthwork.average-end-area",
            reason: "next",
        },
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "alternative",
        },
    ],
    sentence: "The curve starts at {pvc_station} and ends at {pvt_station}, with K = {k}.{if turning_elevation > -1e12} The {curve_type} point is at {turning_station}, elevation {turning_elevation}.{/if}",
    limits: &[("batchRows", 10_000)],
    run: run_vertical,
    ..ToolDef::BLANK
};

const VC_ROW: &[Field] = &[
    Field::new(
        "station",
        "Station",
        "Along the curve",
        Kind::Text { max_len: 24 },
    ),
    len_out("elevation", "Elevation", "On the curve at that station"),
    Field::new(
        "grade",
        "Grade",
        "Slope of the curve there, in percent",
        Kind::Number {
            min: -100.0,
            max: 100.0,
        },
    )
    .precision(Precision::Decimals(3)),
];

pub static VC_TURNING_POINT: ToolDef = ToolDef {
    id: "survey.curves.vertical-curve-turning-point",
    stability: gp_base::tool::Stability::Stable,
    title: "Vertical curve high or low point",
    summary: "The station and elevation of the high point of a crest curve or the low point of a sag curve, and how far it is past the PVC.",
    aliases: &[
        "vertical curve turning point",
        "low point of a sag curve",
        "high point of a crest curve",
    ],
    keywords: &[
        "vertical curve",
        "high point",
        "low point",
        "turning point",
        "sag",
        "crest",
        "drainage inlet",
        "PVC",
    ],
    inputs: VERTICAL_CURVE.inputs,
    outputs: &[
        Field::new(
            "turning_station",
            "High or low point station",
            "Where the grade is zero",
            Kind::Text { max_len: 24 },
        ),
        len_out(
            "turning_elevation",
            "High or low point elevation",
            "Elevation there",
        ),
        len_out(
            "distance_from_pvc",
            "Distance past the PVC",
            "x = −g1 × L / (g2 − g1)",
        ),
        VERTICAL_CURVE.outputs[7],
        VERTICAL_CURVE.outputs[6],
    ],
    errors: &[ErrorCode::OutOfDomain, ErrorCode::UnitMismatch],
    warnings: &["LEGACY_UNIT", "UNIT_ASSUMED"],
    model: "x = −g1·L / (g2 − g1) from the PVC, where the grade g1 + (g2 − g1)·x / L is zero; elevation = PVC elevation + g1·x + (g2 − g1)·x² / (2L), grades as ratios (Ghilani & Wolf 2021, ch. 25)",
    accuracy: "Exact for a symmetrical parabolic curve",
    when_to_use: "Use this to find where water collects on a sag curve or where a crest curve tops out, to place a drainage inlet or check clearance. Enter the incoming and outgoing grades in percent, the curve length or its K value, and the PVI station and elevation. The tool returns the station and elevation of the high or low point and its distance past the start of the curve.",
    limitations: "A curve has a high or low point inside it only when its two grades have opposite signs; otherwise the highest and lowest points are its ends, and the tool says so instead of returning a point. The curve is an equal-tangent parabola, so use the unequal vertical curve tool for an unsymmetrical one. Elevations are along the design profile, not the ground.",
    references: VERTICAL_CURVE.references,
    examples: &[Example {
        id: "primary",
        title: "A sag from −3.5% to +1.5% over 400 ft",
        input: r#"{"g1":-3.5,"g2":1.5,"length":"400 ft","pvi_station":"24+50","pvi_elevation":"612.40 ft"}"#,
        source: "Arithmetic on the parabola: low point 280 ft past the PVC, at 25+30, elevation 614.50 ft",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.curves.vertical-curve",
            reason: "parent",
        },
        Related {
            id: "survey.curves.vertical-curve-elevations",
            reason: "next",
        },
        Related {
            id: "survey.curves.unequal-vertical-curve",
            reason: "alternative",
        },
    ],
    sentence: "The {curve_type} point is at {turning_station}, elevation {turning_elevation}, {distance_from_pvc} past the PVC.",
    limits: &[("batchRows", 10_000)],
    run: run_vc_turning_point,
    ..ToolDef::BLANK
};

pub static VC_ELEVATIONS: ToolDef = ToolDef {
    id: "survey.curves.vertical-curve-elevations",
    title: "Vertical curve elevations by station",
    summary: "The elevation and grade at each station along a vertical curve, at an interval you choose or at one station, from the PVC to the PVT.",
    aliases: &[
        "vertical curve elevations",
        "vertical curve station elevations",
        "vertical curve grade sheet",
    ],
    keywords: &[
        "vertical curve",
        "elevations",
        "stations",
        "grade sheet",
        "profile grade",
        "tangent offset",
        "PVC",
        "PVT",
    ],
    inputs: &[
        VERTICAL_CURVE.inputs[0],
        VERTICAL_CURVE.inputs[1],
        VERTICAL_CURVE.inputs[2],
        VERTICAL_CURVE.inputs[3],
        VERTICAL_CURVE.inputs[4],
        VERTICAL_CURVE.inputs[5],
        len(
            "interval",
            "Station interval",
            "Like 50 ft; default is every full station (100 ft or 20 m)",
        ),
        Field::new(
            "station",
            "One station",
            "Instead of a table, the elevation at this station, like 9+25",
            Kind::Text { max_len: 16 },
        ),
    ],
    outputs: &[
        Field::new(
            "rows",
            "Elevations",
            "The PVC, each station at the interval, and the PVT",
            Kind::List {
                items: VC_ROW,
                min: 1,
                max: 10_002,
            },
        ),
        VERTICAL_CURVE.outputs[2],
        VERTICAL_CURVE.outputs[4],
    ],
    errors: &[ErrorCode::OutOfDomain, ErrorCode::UnitMismatch],
    warnings: &["LEGACY_UNIT", "UNIT_ASSUMED", "EXPERIMENTAL_TOOL"],
    model: "Elevation at x past the PVC = PVC elevation + g1·x + (g2 − g1)·x² / (2L); grade there = g1 + (g2 − g1)·x / L, grades as ratios (Ghilani & Wolf 2021, ch. 25)",
    accuracy: "Exact for a symmetrical parabolic curve",
    when_to_use: "Use this to build the grade sheet for a vertical curve: the design elevation at every station to be staked. Enter the incoming and outgoing grades in percent, the curve length or its K value, and the PVI station and elevation. Set an interval such as 25 or 50 ft, or leave it for every full station, or give one station to get its elevation alone. Each row carries the grade at that station as well.",
    limitations: "Rows fall on even multiples of the interval, plus the PVC and PVT, so odd stations need the single-station form. A station outside the curve is refused, because it lies on a tangent grade, not on the curve. The curve is an equal-tangent parabola; use the unequal vertical curve tool for an unsymmetrical one. Elevations are design profile grade, not subgrade or ground.",
    references: VERTICAL_CURVE.references,
    examples: &[Example {
        id: "primary",
        title: "A crest from +1.2% to −2.4% over 300 ft, every 50 ft",
        input: r#"{"g1":1.2,"g2":-2.4,"length":"300 ft","pvi_station":"31+00","pvi_elevation":"248.60 ft","interval":"50 ft"}"#,
        source: "Arithmetic on the parabola: PVC 29+50 at 246.80 ft, PVT 32+50 at 245.00 ft",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.curves.vertical-curve",
            reason: "parent",
        },
        Related {
            id: "survey.curves.vertical-curve-turning-point",
            reason: "next",
        },
        Related {
            id: "survey.earthwork.profile-grades",
            reason: "alternative",
        },
    ],
    sentence: "The curve runs from {pvc_station} to {pvt_station}; each row gives the elevation and grade at its station.",
    limits: &[("batchRows", 1_000)],
    run: run_vc_elevations,
    ..ToolDef::BLANK
};

/// Which part of the vertical curve a focused operation reports.
#[derive(Clone, Copy, PartialEq)]
enum VerticalMode {
    TurningPoint,
    Elevations,
}

fn run_vc_turning_point(ctx: &mut Ctx) -> Result<Json, ToolError> {
    vertical(ctx, Some(VerticalMode::TurningPoint))
}

fn run_vc_elevations(ctx: &mut Ctx) -> Result<Json, ToolError> {
    vertical(ctx, Some(VerticalMode::Elevations))
}

fn run_vertical(ctx: &mut Ctx) -> Result<Json, ToolError> {
    vertical(ctx, None)
}

fn vertical(ctx: &mut Ctx, mode: Option<VerticalMode>) -> Result<Json, ToolError> {
    let g1 = ctx.number("g1")?.expect("required");
    let g2 = ctx.number("g2")?.expect("required");
    let pvi_e = ctx.req_quantity("pvi_elevation")?;
    let (l, u) = match (ctx.quantity("length")?, ctx.number("k")?) {
        (Some(l), None) => {
            let u = common_unit(&[("/length", l), ("/pvi_elevation", pvi_e)])?;
            (l.to(u), u)
        }
        (None, Some(k)) => (k * (g2 - g1).abs(), pvi_e.unit),
        _ => {
            return Err(ToolError::invalid(
                "/length",
                "Give the curve length or the K value, not both.",
            ));
        }
    };
    if l <= 0.0 || g1 == g2 {
        return Err(ToolError::invalid(
            "/length",
            "The curve needs a positive length and two different grades.",
        ));
    }
    let pvi_s = station(ctx, "pvi_station")?.expect("required");
    let y_pvi = pvi_e.to(u);
    let (a1, a2) = (g1 / 100.0, g2 / 100.0);
    let pvc_s = pvi_s - l / 2.0;
    let y_pvc = y_pvi - a1 * l / 2.0;
    let y_pvt = y_pvi + a2 * l / 2.0;
    let metric = is_metric(u);
    let q = |v: f64| Q { value: v, unit: u };
    let crest = a2 < a1;
    let mut out: Vec<(&str, Json)> = Vec::new();
    let x = -a1 * l / (a2 - a1);
    // The parabola: elevation at a distance past the PVC.
    let elevation_at = |d: f64| y_pvc + a1 * d + (a2 - a1) * d * d / (2.0 * l);
    let turning = (x > 0.0 && x < l).then(|| (pvc_s + x, elevation_at(x)));
    if mode == Some(VerticalMode::TurningPoint) && turning.is_none() {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "Both grades run the same way, so this curve has no high or low point inside it: its highest and lowest points are its ends.",
        )
        .at("/g2"));
    }
    if mode == Some(VerticalMode::Elevations) {
        let row = |ctx: &mut Ctx, d: f64| {
            Json::obj(vec![
                ("station", Json::str(fmt_station(pvc_s + d, metric))),
                ("elevation", ctx.emit("elevation", q(elevation_at(d)), u)),
                ("grade", Json::Num(g1 + (g2 - g1) * d / l)),
            ])
        };
        let rows = match station(ctx, "station")? {
            Some(s) => {
                if ctx.is_set("interval") {
                    return Err(ToolError::invalid(
                        "/station",
                        "Give one station or an interval, not both.",
                    ));
                }
                let d = s - pvc_s;
                if !(0.0..=l).contains(&d) {
                    return Err(ToolError::new(
                        ErrorCode::OutOfDomain,
                        format!(
                            "That station is outside the curve, which runs from {} to {}.",
                            fmt_station(pvc_s, metric),
                            fmt_station(pvc_s + l, metric)
                        ),
                    )
                    .at("/station"));
                }
                vec![row(ctx, d)]
            }
            None => {
                let step = match ctx.quantity("interval")? {
                    Some(step) => {
                        common_unit(&[("/pvi_elevation", pvi_e), ("/interval", step)])?;
                        step.to(u)
                    }
                    None if metric => 20.0,
                    None => 100.0,
                };
                if step.is_nan() || step <= 0.0 || l / step > 10_000.0 {
                    return Err(ToolError::invalid(
                        "/interval",
                        "The interval must be positive and give at most 10,000 rows.",
                    ));
                }
                // The PVC, each even multiple of the interval inside the curve, and the PVT.
                let mut at = vec![0.0];
                let mut d = ((pvc_s / step).floor() + 1.0) * step - pvc_s;
                while d < l - 1e-9 * step {
                    if d > 1e-9 * step {
                        at.push(d);
                    }
                    d += step;
                }
                at.push(l);
                at.into_iter().map(|d| row(ctx, d)).collect()
            }
        };
        return Ok(Json::obj(vec![
            ("rows", Json::Arr(rows)),
            ("pvc_station", Json::str(fmt_station(pvc_s, metric))),
            ("pvt_station", Json::str(fmt_station(pvc_s + l, metric))),
        ]));
    }
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |v: f64, d: u8| display::number(v, Precision::Decimals(d), fmt);
        let a = g2 - g1;
        ctx.step(
            "Algebraic difference",
            "A = g2 − g1, in percent",
            format!("{}% − {}%", n(g2, 3), n(g1, 3)),
            format!("{}%", n(a, 3)),
        );
        ctx.step(
            "Rate of change",
            "K = L / |A|, the length per percent of grade change",
            format!("{} {} / {}%", n(l, 3), u.symbol, n(a.abs(), 3)),
            format!("{} {} per %", n(l / a.abs(), 3), u.symbol),
        );
        match turning {
            Some((st, _)) => ctx.step(
                if crest { "High point" } else { "Low point" },
                "x = −g1 × L / A from the PVC, where the grade reaches zero",
                format!(
                    "−{}% × {} {} / {}%, from station {}",
                    n(g1, 3),
                    n(l, 3),
                    u.symbol,
                    n(a, 3),
                    fmt_station(pvc_s, metric)
                ),
                fmt_station(st, metric),
            ),
            None => ctx.step(
                "No high or low point",
                "both grades run the same way, so the curve has none inside it",
                format!("g1 {}% and g2 {}%", n(g1, 3), n(g2, 3)),
                fmt_station(pvc_s, metric),
            ),
        }
    }
    if let Some((s, y)) = turning {
        out.push(("turning_station", Json::str(fmt_station(s, metric))));
        out.push(("turning_elevation", ctx.emit("turning_elevation", q(y), u)));
    }
    if mode == Some(VerticalMode::TurningPoint) {
        out.push(("distance_from_pvc", ctx.emit("distance_from_pvc", q(x), u)));
        out.push(("curve_type", Json::str(if crest { "high" } else { "low" })));
        out.push(("k", Json::Num(l / (g2 - g1).abs())));
        return Ok(Json::obj(out));
    }
    out.push(("pvc_station", Json::str(fmt_station(pvc_s, metric))));
    out.push(("pvc_elevation", ctx.emit("pvc_elevation", q(y_pvc), u)));
    out.push(("pvt_station", Json::str(fmt_station(pvc_s + l, metric))));
    out.push(("pvt_elevation", ctx.emit("pvt_elevation", q(y_pvt), u)));
    out.push(("k", Json::Num(l / (g2 - g1).abs())));
    out.push(("curve_type", Json::str(if crest { "high" } else { "low" })));
    if turning.is_none() {
        out.push(("turning_note", Json::str("No high or low point lies within the curve: both grades have the same sign, so the highest or lowest point is at an end.")));
    }
    Ok(Json::obj(out))
}

// ---------------------------------------------------------------- earthwork

const fn area_in(name: &'static str, title: &'static str, help: &'static str) -> Field {
    Field::new(
        name,
        title,
        help,
        Kind::Quantity {
            q: QT::Area,
            unit: "ft2",
        },
    )
}

const VOLUME_OUT: [Field; 2] = [
    Field::new(
        "volume",
        "Volume",
        "Volume between the sections",
        Kind::Quantity {
            q: QT::Volume,
            unit: "yd3",
        },
    )
    .precision(Precision::Decimals(2)),
    Field::new(
        "volume_ft3",
        "Volume (ft³)",
        "In cubic feet",
        Kind::Quantity {
            q: QT::Volume,
            unit: "ft3",
        },
    )
    .precision(Precision::Decimals(1)),
];

pub static AVERAGE_END_AREA: ToolDef = ToolDef {
    id: "survey.earthwork.average-end-area",
    stability: gp_base::tool::Stability::Stable,
    title: "Average end area volume",
    summary: "Earthwork volume between two cross-sections by the average end area method, in cubic yards and cubic feet.",
    aliases: &["cubic yards calculator", "end area volume"],
    keywords: &[
        "earthwork",
        "cut",
        "fill",
        "cross-section",
        "cubic yards",
        "average end area",
    ],
    inputs: &[
        area_in("area1", "End area A1", "Like 120 ft²")
            .required()
            .core(),
        area_in("area2", "End area A2", "Like 180 ft²")
            .required()
            .core(),
        len("length", "Distance between sections", "Like 100 ft")
            .required()
            .core(),
    ],
    outputs: &[VOLUME_OUT[0], VOLUME_OUT[1]],
    errors: &[ErrorCode::InvalidInput],
    warnings: &["UNIT_ASSUMED"],
    when_to_use: "Use this to estimate cut or fill between two cross-sections a known distance apart, such as consecutive stations on a road, ditch, or pad: the method most highway agencies and contractors use for earthwork quantities and pay items. Run it once per pair of sections and add the results, keeping cut and fill separate.",
    limitations: "The method treats the ground between the sections as changing evenly from one end area to the other, so it overstates the volume when one section is much smaller than the other, as where a cut runs out to a point; the prismoidal formula with a measured middle section is closer there. Each area must already be one kind of material, cut or fill, not a net of both.",
    model: "V = L·(A1 + A2)/2",
    accuracy: "Exact for the method; overestimates for pyramidal sections compared with the prismoidal formula",
    references: &[GHILANI],
    examples: &[Example {
        id: "primary",
        title: "120 and 180 ft² sections 100 ft apart",
        input: r#"{"area1":"120 ft2","area2":"180 ft2","length":"100 ft"}"#,
        source: "add-survey-suite scenario: 15,000 ft³ = 555.56 yd³",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.earthwork.prismoidal",
            reason: "alternative",
        },
        Related {
            id: "survey.earthwork.section-area",
            reason: "parent",
        },
        Related {
            id: "survey.earthwork.shrink-swell",
            reason: "next",
        },
    ],
    sentence: "The volume is {volume} ({volume_ft3}).",
    limits: &[("batchRows", 10_000)],
    run: run_aea,
    ..ToolDef::BLANK
};

fn areas_len(ctx: &mut Ctx) -> Result<(f64, f64, f64), ToolError> {
    let m2 = unit(QT::Area, "m2");
    let a1 = ctx.req_quantity("area1")?.to(m2);
    let a2 = ctx.req_quantity("area2")?.to(m2);
    let l = ctx.req_quantity("length")?.to(unit(QT::Length, "m"));
    if a1 < 0.0 || a2 < 0.0 || l <= 0.0 {
        return Err(ToolError::invalid(
            "/length",
            "Areas cannot be negative and the length must be positive.",
        ));
    }
    Ok((a1, a2, l))
}

fn volume_out(ctx: &mut Ctx, v_m3: f64) -> Vec<(&'static str, Json)> {
    let q = Q {
        value: v_m3,
        unit: unit(QT::Volume, "m3"),
    };
    vec![
        ("volume", ctx.out("volume", q)),
        (
            "volume_ft3",
            ctx.emit("volume_ft3", q, unit(QT::Volume, "ft3")),
        ),
    ]
}

fn run_aea(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let (a1, a2, l) = areas_len(ctx)?;
    Ok(Json::obj(volume_out(ctx, l * (a1 + a2) / 2.0)))
}

pub static PRISMOIDAL: ToolDef = ToolDef {
    id: "survey.earthwork.prismoidal",
    title: "Prismoidal volume",
    summary: "Earthwork volume by the prismoidal formula with a measured middle section, and its difference from the average end area method.",
    aliases: &["prismoidal formula"],
    keywords: &[
        "prismoidal",
        "earthwork",
        "volume",
        "middle area",
        "cut",
        "fill",
    ],
    inputs: &[
        area_in("area1", "End area A1", "Like 120 ft²")
            .required()
            .core(),
        area_in("area2", "End area A2", "Like 180 ft²")
            .required()
            .core(),
        area_in(
            "area_middle",
            "Measured middle area Am",
            "Measured at the midpoint, like 148 ft²",
        )
        .required()
        .core(),
        len("length", "Distance between end sections", "Like 100 ft")
            .required()
            .core(),
    ],
    outputs: &[
        VOLUME_OUT[0],
        VOLUME_OUT[1],
        Field::new(
            "difference",
            "Average end area minus prismoidal",
            "Overestimate by the simpler method",
            Kind::Quantity {
                q: QT::Volume,
                unit: "yd3",
            },
        )
        .precision(Precision::Decimals(2)),
    ],
    warnings: &[
        "PRISMOIDAL_MIDDLE_AREA_AVERAGED",
        "UNIT_ASSUMED",
        "EXPERIMENTAL_TOOL",
    ],
    model: "V = L/6·(A1 + 4·Am + A2)",
    accuracy: "Exact for prismoids; needs a measured middle area",
    when_to_use: "Use this when you need a closer earthwork volume between two cross-sections than average end areas give, and you have measured the section halfway between them. Enter the two end areas, the middle area, and the distance between the ends. It returns the volume in your units and in cubic feet, and how far the average end area result differs from it. That difference helps you judge when the extra field shot is worth it on pay items.",
    limitations: "The middle area must be measured in the field, not averaged from the two ends; an averaged middle gives almost the same answer as average end areas, and the tool warns when the middle looks averaged. The formula assumes the ground changes smoothly between sections. Each area must be all cut or all fill. Which method a job pays by is set by its contract, not by this tool.",
    references: &[GHILANI],
    examples: &[Example {
        id: "primary",
        title: "Middle area 148 ft² measured",
        input: r#"{"area1":"120 ft2","area2":"180 ft2","area_middle":"148 ft2","length":"100 ft"}"#,
        source: "add-survey-suite scenario: 14,866.7 ft³",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[Related {
        id: "survey.earthwork.average-end-area",
        reason: "alternative",
    }],
    sentence: "The prismoidal volume is {volume} ({volume_ft3}), {abs(difference)} less than average end areas.{warn PRISMOIDAL_MIDDLE_AREA_AVERAGED} The middle area looks averaged, not measured.{/warn}",
    limits: &[("batchRows", 10_000)],
    run: run_prismoidal,
    ..ToolDef::BLANK
};

fn run_prismoidal(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let (a1, a2, l) = areas_len(ctx)?;
    let am = ctx.req_quantity("area_middle")?.to(unit(QT::Area, "m2"));
    if am < 0.0 {
        return Err(ToolError::invalid(
            "/area_middle",
            "The middle area cannot be negative. Enter the cut or fill area of the middle section as a positive number.",
        ));
    }
    let mean = (a1 + a2) / 2.0;
    if (am - mean).abs() <= 1e-9 * mean.max(1e-12) {
        ctx.warnings.push(
            Warning::new(
                "PRISMOIDAL_MIDDLE_AREA_AVERAGED",
                "The middle area equals the average of the end areas, which makes the prismoidal formula the same as average end area. Measure the middle section.",
            )
            .at("/area_middle"),
        );
    }
    let v = l / 6.0 * (a1 + 4.0 * am + a2);
    let mut out = volume_out(ctx, v);
    let d = Q {
        value: l * mean - v,
        unit: unit(QT::Volume, "m3"),
    };
    out.push(("difference", ctx.out("difference", d)));
    Ok(Json::obj(out))
}

pub static SHRINK_SWELL: ToolDef = ToolDef {
    id: "survey.earthwork.shrink-swell",
    title: "Swell, shrink, and truck loads",
    summary: "Loose and compacted volumes from a bank volume with your swell and shrink factors, and the truck loads to haul it.",
    aliases: &[
        "truck loads calculator",
        "swell factor",
        "bank to loose yards",
    ],
    keywords: &[
        "swell",
        "shrink",
        "bank",
        "loose",
        "compacted",
        "haul",
        "truck loads",
    ],
    inputs: &[
        Field::new(
            "bank_volume",
            "Bank volume",
            "In place, like 1000 yd3",
            Kind::Quantity {
                q: QT::Volume,
                unit: "yd3",
            },
        )
        .required()
        .core(),
        Field::new(
            "swell",
            "Swell",
            "Percent, like 25 (soil-specific; typical values are reference only)",
            Kind::Number {
                min: 0.0,
                max: 200.0,
            },
        )
        .required()
        .core(),
        Field::new(
            "shrink",
            "Shrink",
            "Percent, like 10",
            Kind::Number {
                min: 0.0,
                max: 90.0,
            },
        )
        .core(),
        Field::new(
            "truck_capacity",
            "Truck capacity",
            "Loose volume per load, like 12 yd3",
            Kind::Quantity {
                q: QT::Volume,
                unit: "yd3",
            },
        )
        .core(),
    ],
    outputs: &[
        Field::new(
            "loose_volume",
            "Loose volume",
            "After excavation",
            Kind::Quantity {
                q: QT::Volume,
                unit: "yd3",
            },
        )
        .precision(Precision::Decimals(1)),
        Field::new(
            "compacted_volume",
            "Compacted volume",
            "After placement",
            Kind::Quantity {
                q: QT::Volume,
                unit: "yd3",
            },
        )
        .precision(Precision::Decimals(1))
        .optional(),
        Field::new(
            "loads",
            "Truck loads",
            "Rounded up",
            Kind::Number {
                min: 0.0,
                max: 1e12,
            },
        )
        .precision(Precision::Decimals(0))
        .optional(),
    ],
    warnings: &["UNIT_ASSUMED", "EXPERIMENTAL_TOOL"],
    model: "Loose = bank × (1 + swell); compacted = bank × (1 − shrink)",
    accuracy: "Exact for the factors given; real factors vary with soil and moisture",
    when_to_use: "Use this when you know the bank volume of soil in place and need to plan the haul and the fill it will make. Enter the bank volume, your swell and shrink percents, and the loose capacity of one truck. It returns the loose volume after digging, the compacted volume after placing, and the number of truck loads rounded up. Those numbers feed haul bids, truck schedules, and checks on how much borrow a job needs.",
    limitations: "The factors are yours, and real swell and shrink change with soil type, moisture, and how hard the fill is worked, so values from tests or past jobs on the same soil deserve the most trust. Both factors apply to the same bank volume. Truck loads count volume only; a load of wet clay or rock may reach the weight limit first. The tool does not price or time the haul.",
    references: &[GHILANI],
    examples: &[Example {
        id: "primary",
        title: "1,000 bank yd³ at 25% swell in 12 yd³ trucks",
        input: r#"{"bank_volume":"1000 yd3","swell":25,"truck_capacity":"12 yd3"}"#,
        source: "add-survey-suite scenario: 1,250 loose yd³, 105 loads",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[Related {
        id: "survey.earthwork.average-end-area",
        reason: "parent",
    }],
    sentence: "That is {loose_volume} loose{if loads > 0}, or {loads} truck loads{/if}.",
    limits: &[("batchRows", 10_000)],
    run: run_shrink_swell,
    ..ToolDef::BLANK
};

pub static HAUL_LOADS: ToolDef = ToolDef {
    id: "survey.earthwork.haul-loads",
    title: "Truck loads to haul a cut",
    summary: "The number of truck loads to haul a bank volume, from the swell that loosens it and the truck's capacity, rounded up to whole loads.",
    aliases: &[
        "haul loads calculator",
        "how many truck loads",
        "dump truck loads",
    ],
    keywords: &[
        "haul",
        "truck loads",
        "dump truck",
        "swell",
        "loose volume",
        "bank volume",
        "export",
        "trucking",
    ],
    inputs: &[
        SHRINK_SWELL.inputs[0],
        SHRINK_SWELL.inputs[1],
        SHRINK_SWELL.inputs[3].required().core(),
    ],
    outputs: &[
        Field::new(
            "loads",
            "Truck loads",
            "Loose volume ÷ truck capacity, rounded up",
            Kind::Number {
                min: 0.0,
                max: 1e12,
            },
        )
        .precision(Precision::Decimals(0)),
        SHRINK_SWELL.outputs[0],
        Field::new(
            "last_load",
            "Last load",
            "What the final truck carries",
            Kind::Quantity {
                q: QT::Volume,
                unit: "yd3",
            },
        )
        .precision(Precision::Decimals(1)),
    ],
    errors: SHRINK_SWELL.errors,
    warnings: SHRINK_SWELL.warnings,
    model: "Loose volume = bank volume × (1 + swell); loads = loose volume ÷ truck capacity, rounded up to a whole truck; the last load carries what is left",
    accuracy: "Exact arithmetic; the count is only as good as the swell factor and how full each truck runs",
    when_to_use: "Use this to turn an excavation quantity into trucking. Enter the bank volume from the takeoff, the swell percent for the material, and what one truck carries. The tool returns the loose volume that has to move, the number of loads rounded up to a whole truck, and how much the last truck carries, so a nearly empty final load is easy to see.",
    limitations: "Swell varies with the soil, its moisture, and how it is dug, so use a factor from your soils report or your own records. Truck capacity here is volume, so heavy material may be limited by legal weight before the box is full. It does not schedule cycles, count trucks needed per hour, or price the haul.",
    references: SHRINK_SWELL.references,
    examples: &[Example {
        id: "primary",
        title: "850 bank yd³ at 30% swell in 16 yd³ trucks",
        input: r#"{"bank_volume":"850 yd3","swell":30,"truck_capacity":"16 yd3"}"#,
        source: "Arithmetic: 1,105 loose yd³ is 69.06 loads, so 70",
    }],
    primary_example: "primary",
    visualization: SHRINK_SWELL.visualization,
    related: &[
        Related {
            id: "survey.earthwork.shrink-swell",
            reason: "parent",
        },
        Related {
            id: "survey.earthwork.average-end-area",
            reason: "alternative",
        },
        Related {
            id: "survey.earthwork.borrow-pit",
            reason: "alternative",
        },
    ],
    sentence: "Hauling {loose_volume} loose takes {loads} truck loads.",
    limits: SHRINK_SWELL.limits,
    run: run_haul_loads,
    ..ToolDef::BLANK
};

fn run_haul_loads(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let bank = ctx.req_quantity("bank_volume")?;
    let cap = ctx.req_quantity("truck_capacity")?;
    let m3 = unit(QT::Volume, "m3");
    let (b, c) = (bank.to(m3), cap.to(m3));
    if b < 0.0 {
        return Err(ToolError::invalid(
            "/bank_volume",
            "The volume cannot be negative.",
        ));
    }
    if c <= 0.0 {
        return Err(ToolError::invalid(
            "/truck_capacity",
            "Truck capacity must be positive.",
        ));
    }
    let swell = ctx.number("swell")?.expect("required") / 100.0;
    let loose = b * (1.0 + swell);
    let loads = haul_loads(loose, c);
    // What is left for the final truck after the full ones.
    let last = if loads == 0.0 {
        0.0
    } else {
        loose - (loads - 1.0) * c
    };
    let q = |value: f64| Q { value, unit: m3 };
    Ok(Json::obj(vec![
        ("loads", Json::Num(loads)),
        ("loose_volume", ctx.out("loose_volume", q(loose))),
        ("last_load", ctx.emit("last_load", q(last), cap.unit)),
    ]))
}

/// Whole truck loads for a loose volume, rounded up, allowing for binary
/// round-off on exact multiples.
fn haul_loads(loose: f64, capacity: f64) -> f64 {
    (loose / capacity * (1.0 - 1e-12)).ceil()
}

fn run_shrink_swell(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let bank = ctx.req_quantity("bank_volume")?;
    let m3 = unit(QT::Volume, "m3");
    let b = bank.to(m3);
    if b < 0.0 {
        return Err(ToolError::invalid(
            "/bank_volume",
            "The volume cannot be negative.",
        ));
    }
    let swell = ctx.number("swell")?.expect("required") / 100.0;
    let loose = b * (1.0 + swell);
    let mut out = vec![(
        "loose_volume",
        ctx.out(
            "loose_volume",
            Q {
                value: loose,
                unit: m3,
            },
        ),
    )];
    if let Some(sh) = ctx.number("shrink")? {
        out.push((
            "compacted_volume",
            ctx.out(
                "compacted_volume",
                Q {
                    value: b * (1.0 - sh / 100.0),
                    unit: m3,
                },
            ),
        ));
    }
    if let Some(cap) = ctx.quantity("truck_capacity")? {
        let c = cap.to(m3);
        if c <= 0.0 {
            return Err(ToolError::invalid(
                "/truck_capacity",
                "Truck capacity must be positive.",
            ));
        }
        let loads = haul_loads(loose, c);
        out.push(("loads", Json::Num(loads)));
    }
    Ok(Json::obj(out))
}

// ---------------------------------------------------------------- reductions

const GRID_SCALE: Field = Field::new(
    "grid_scale",
    "Grid scale factor",
    "Point scale factor from the projection, like 0.99991",
    Kind::Number { min: 0.9, max: 1.1 },
)
.required()
.core();
const ELLIPSOID_HEIGHT: Field = len(
    "ellipsoid_height",
    "Ellipsoid height",
    "Height above the ellipsoid, like 1,500 ft (or give elevation and geoid height)",
)
.core();
const ELEVATION: Field = len("elevation", "Orthometric elevation", "Like 1,530 ft");
const GEOID_HEIGHT: Field = len(
    "geoid_height",
    "Geoid height N",
    "Like -30 ft (negative in the conterminous US)",
);
const GROUND_DISTANCE: Field = len(
    "ground_distance",
    "Ground distance",
    "To convert to grid, like 1000 ft",
)
.core();
const GRID_DISTANCE: Field = len(
    "grid_distance",
    "Grid distance",
    "To convert to ground, like 1000 ft",
);
const EARTH_RADIUS: Field = len(
    "radius",
    "Earth radius",
    "Default 20,906,000 ft (6,372,000 m), as in NOAA Manual NOS NGS 5",
);
const EARTH_RADIUS_DEFAULT: &[Assumption] = &[Assumption {
    name: "Default mean Earth radius for the elevation factor, as in NGS Manual 5",
    value: "6372000",
    unit: "m",
    source: "spcs83",
}];
const COMBINED_FACTOR_OUT: Field = Field::new(
    "combined_factor",
    "Combined factor",
    "Grid factor × elevation factor",
    Kind::Number { min: 0.0, max: 2.0 },
)
.precision(Precision::Decimals(8));
const ELEVATION_FACTOR_OUT: Field = Field::new(
    "elevation_factor",
    "Elevation factor",
    "R / (R + h)",
    Kind::Number { min: 0.0, max: 2.0 },
)
.precision(Precision::Decimals(8));
const GRID_DISTANCE_OUT: Field =
    len_out("grid_distance", "Grid distance", "Ground × combined factor");
const GROUND_DISTANCE_OUT: Field = len_out(
    "ground_distance",
    "Ground distance",
    "Grid ÷ combined factor",
);

pub static COMBINED_FACTOR: ToolDef = ToolDef {
    id: "survey.reduction.combined-factor",
    stability: gp_base::tool::Stability::Stable,
    title: "Combined scale factor (grid and ground)",
    summary: "The elevation factor and combined factor from a grid scale factor and height, and conversion of a distance between grid and ground.",
    aliases: &["combined factor calculator", "combined scale factor"],
    keywords: &[
        "combined factor",
        "grid factor",
        "elevation factor",
        "grid to ground",
        "state plane",
        "scale factor",
    ],
    inputs: &[
        GRID_SCALE,
        ELLIPSOID_HEIGHT,
        ELEVATION,
        GEOID_HEIGHT,
        GROUND_DISTANCE,
        GRID_DISTANCE,
        EARTH_RADIUS,
    ],
    outputs: &[
        COMBINED_FACTOR_OUT,
        ELEVATION_FACTOR_OUT,
        GRID_DISTANCE_OUT.optional(),
        GROUND_DISTANCE_OUT.optional(),
    ],
    errors: &[ErrorCode::UnitMismatch],
    warnings: &[
        "ORTHOMETRIC_AS_ELLIPSOIDAL",
        "LEGACY_UNIT",
        "UNIT_ASSUMED",
        "EXPERIMENTAL_TOOL",
    ],
    model: "Elevation factor = R/(R + h) with h the ellipsoid height; combined factor = grid factor × elevation factor (Stem 1990)",
    accuracy: "About 1 ppm with the mean radius; better with a local radius of curvature",
    when_to_use: "Use this before a grid distance becomes a ground distance or the other way round: the elevation factor from the height, the combined factor with the grid scale factor, and the converted distance. It is the reduction every project on State Plane or UTM coordinates needs.",
    limitations: "The elevation factor uses the mean radius unless you give a local radius of curvature, which is about a part per million either way, and heights must be above the ellipsoid rather than above sea level. The grid scale factor belongs to the point or the line you are reducing; using one factor across a long project is where the error usually comes from.",
    references: &[STEM],
    examples: &[Example {
        id: "primary",
        title: "Grid factor 0.99991 at 1,500 ft ellipsoid height",
        input: r#"{"grid_scale":0.99991,"ellipsoid_height":"1500 ft","ground_distance":"1000 ft"}"#,
        source: "NOAA Manual NOS NGS 5 formula with R = 20,906,000 ft",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.cogo.inverse",
            reason: "next",
        },
        Related {
            id: "geodesy.spcs.spcs83-forward",
            reason: "parent",
        },
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "next",
        },
    ],
    assumptions: EARTH_RADIUS_DEFAULT,
    sentence: "The combined factor is {combined_factor}.{if grid_distance > 0} A ground distance of {ground_distance} is {grid_distance} on the grid.{/if}{warn ORTHOMETRIC_AS_ELLIPSOIDAL} The elevation was used as the ellipsoid height.{/warn}",
    limits: &[("batchRows", 10_000)],
    run: run_combined,
    ..ToolDef::BLANK
};

pub static ELEVATION_FACTOR: ToolDef = ToolDef {
    stability: gp_base::tool::Stability::Stable,
    id: "survey.reduction.elevation-factor",
    title: "Elevation factor",
    summary: "The elevation (sea-level) factor that scales a ground distance down to the ellipsoid, from the ellipsoid height or from an elevation and geoid height.",
    aliases: &[
        "elevation factor calculator",
        "sea level factor",
        "ellipsoid reduction factor",
    ],
    keywords: &[
        "elevation factor",
        "sea level factor",
        "ellipsoid height",
        "geoid height",
        "state plane",
        "reduction to the ellipsoid",
    ],
    inputs: &[ELLIPSOID_HEIGHT, ELEVATION, GEOID_HEIGHT, EARTH_RADIUS],
    outputs: &[
        ELEVATION_FACTOR_OUT,
        len_out(
            "ellipsoid_height",
            "Ellipsoid height used",
            "As entered, or elevation + geoid height",
        ),
    ],
    errors: COMBINED_FACTOR.errors,
    warnings: COMBINED_FACTOR.warnings,
    model: "Elevation factor = R/(R + h) with h the ellipsoid height, h = H + N from an orthometric elevation H and geoid height N (Stem 1990)",
    accuracy: "About 1 ppm with the mean radius; better with a local radius of curvature",
    when_to_use: "Use this to reduce a horizontal ground distance to the ellipsoid, the first half of a grid reduction on State Plane or UTM coordinates. Enter the ellipsoid height of the line, or its elevation with the geoid height, and the tool returns the elevation factor and the height it used. Multiply a ground distance by the factor to get the ellipsoid distance, then by the grid scale factor to reach the grid.",
    limitations: "The factor uses the mean radius unless you give a local radius of curvature, which is about a part per million either way. Heights must be above the ellipsoid rather than above sea level, so an elevation without a geoid height is flagged. Use the mean height of the line, since one factor for a line with a large height change is an approximation. It does not include the grid scale factor.",
    references: COMBINED_FACTOR.references,
    examples: &[Example {
        id: "primary",
        title: "1,500 ft above the ellipsoid",
        input: r#"{"ellipsoid_height":"1500 ft"}"#,
        source: "NOAA Manual NOS NGS 5 formula with R = 20,906,000 ft",
    }],
    primary_example: "primary",
    visualization: COMBINED_FACTOR.visualization,
    related: &[
        Related {
            id: "survey.reduction.combined-factor",
            reason: "parent",
        },
        Related {
            id: "survey.reduction.ground-to-grid",
            reason: "next",
        },
        Related {
            id: "survey.reduction.grid-to-ground",
            reason: "next",
        },
    ],
    assumptions: EARTH_RADIUS_DEFAULT,
    sentence: "The elevation factor is {elevation_factor} at an ellipsoid height of {ellipsoid_height}.{warn ORTHOMETRIC_AS_ELLIPSOIDAL} The elevation was used as the ellipsoid height.{/warn}",
    limits: COMBINED_FACTOR.limits,
    run: run_elevation_factor,
    ..ToolDef::BLANK
};

pub static GRID_TO_GROUND: ToolDef = ToolDef {
    stability: gp_base::tool::Stability::Stable,
    id: "survey.reduction.grid-to-ground",
    title: "Grid distance to ground distance",
    summary: "Converts a grid distance to the horizontal ground distance by dividing by the combined factor from the grid scale factor and height.",
    aliases: &[
        "grid to ground",
        "grid to ground distance",
        "grid to ground calculator",
    ],
    keywords: &[
        "grid to ground",
        "ground distance",
        "combined factor",
        "state plane",
        "stakeout",
        "scale factor",
    ],
    inputs: &[
        GRID_DISTANCE.required().core(),
        GRID_SCALE,
        ELLIPSOID_HEIGHT,
        ELEVATION,
        GEOID_HEIGHT,
        EARTH_RADIUS,
    ],
    outputs: &[
        GROUND_DISTANCE_OUT,
        GRID_DISTANCE_OUT,
        COMBINED_FACTOR_OUT,
        ELEVATION_FACTOR_OUT,
    ],
    errors: COMBINED_FACTOR.errors,
    warnings: COMBINED_FACTOR.warnings,
    model: "Ground distance = grid distance ÷ combined factor, with combined factor = grid scale factor × R/(R + h) and h the ellipsoid height (Stem 1990)",
    accuracy: COMBINED_FACTOR.accuracy,
    when_to_use: "Use this when a distance computed from State Plane or UTM coordinates has to be laid out or checked with a tape or total station on the ground. Enter the grid distance, the grid scale factor at the line, and the ellipsoid height, or the elevation with the geoid height. The tool returns the horizontal ground distance along with the combined and elevation factors it used.",
    limitations: "The result is a horizontal distance at the height given, not a slope distance. The grid scale factor belongs to the point or line being reduced, and one factor across a long project is where the error usually comes from. The elevation factor uses the mean radius unless you give a local one, about a part per million either way. Heights must be above the ellipsoid.",
    references: COMBINED_FACTOR.references,
    examples: &[Example {
        id: "primary",
        title: "1,000 ft on the grid, factor 0.99991 at 1,500 ft",
        input: r#"{"grid_distance":"1000 ft","grid_scale":0.99991,"ellipsoid_height":"1500 ft"}"#,
        source: "NOAA Manual NOS NGS 5 formula with R = 20,906,000 ft",
    }],
    primary_example: "primary",
    visualization: COMBINED_FACTOR.visualization,
    related: &[
        Related {
            id: "survey.reduction.combined-factor",
            reason: "parent",
        },
        Related {
            id: "survey.reduction.ground-to-grid",
            reason: "inverse",
        },
        Related {
            id: "survey.cogo.forward",
            reason: "next",
        },
    ],
    assumptions: EARTH_RADIUS_DEFAULT,
    sentence: "A grid distance of {grid_distance} is {ground_distance} on the ground.{warn ORTHOMETRIC_AS_ELLIPSOIDAL} The elevation was used as the ellipsoid height.{/warn}",
    limits: COMBINED_FACTOR.limits,
    run: run_grid_to_ground,
    ..ToolDef::BLANK
};

pub static GROUND_TO_GRID: ToolDef = ToolDef {
    stability: gp_base::tool::Stability::Stable,
    id: "survey.reduction.ground-to-grid",
    title: "Ground distance to grid distance",
    summary: "Converts a horizontal ground distance to the grid distance by multiplying by the combined factor from the grid scale factor and height.",
    aliases: &[
        "ground to grid",
        "ground to grid distance",
        "ground to grid calculator",
    ],
    keywords: &[
        "ground to grid",
        "grid distance",
        "combined factor",
        "state plane",
        "traverse reduction",
        "scale factor",
    ],
    inputs: &[
        GROUND_DISTANCE.required(),
        GRID_SCALE,
        ELLIPSOID_HEIGHT,
        ELEVATION,
        GEOID_HEIGHT,
        EARTH_RADIUS,
    ],
    outputs: &[
        GRID_DISTANCE_OUT,
        GROUND_DISTANCE_OUT,
        COMBINED_FACTOR_OUT,
        ELEVATION_FACTOR_OUT,
    ],
    errors: COMBINED_FACTOR.errors,
    warnings: COMBINED_FACTOR.warnings,
    model: "Grid distance = ground distance × combined factor, with combined factor = grid scale factor × R/(R + h) and h the ellipsoid height (Stem 1990)",
    accuracy: COMBINED_FACTOR.accuracy,
    when_to_use: "Use this to reduce a measured horizontal distance to the grid before computing State Plane or UTM coordinates from it. Enter the ground distance, the grid scale factor at the line, and the ellipsoid height, or the elevation with the geoid height. The tool returns the grid distance along with the combined and elevation factors it used, ready for a traverse or an inverse check.",
    limitations: "The ground distance must already be horizontal, so reduce a slope distance first. The grid scale factor belongs to the point or line being reduced, and one factor across a long project is where the error usually comes from. The elevation factor uses the mean radius unless you give a local one, about a part per million either way. Heights must be above the ellipsoid.",
    references: COMBINED_FACTOR.references,
    examples: &[Example {
        id: "primary",
        title: "1,000 ft on the ground, factor 0.99991 at 1,500 ft",
        input: r#"{"ground_distance":"1000 ft","grid_scale":0.99991,"ellipsoid_height":"1500 ft"}"#,
        source: "NOAA Manual NOS NGS 5 formula with R = 20,906,000 ft",
    }],
    primary_example: "primary",
    visualization: COMBINED_FACTOR.visualization,
    related: &[
        Related {
            id: "survey.reduction.combined-factor",
            reason: "parent",
        },
        Related {
            id: "survey.reduction.grid-to-ground",
            reason: "inverse",
        },
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "next",
        },
    ],
    assumptions: EARTH_RADIUS_DEFAULT,
    sentence: "A ground distance of {ground_distance} is {grid_distance} on the grid.{warn ORTHOMETRIC_AS_ELLIPSOIDAL} The elevation was used as the ellipsoid height.{/warn}",
    limits: COMBINED_FACTOR.limits,
    run: run_ground_to_grid,
    ..ToolDef::BLANK
};

/// Which part of the combined-factor reduction a focused operation reports.
#[derive(Clone, Copy, PartialEq)]
enum FactorMode {
    ElevationFactor,
    GridToGround,
    GroundToGrid,
}

fn run_elevation_factor(ctx: &mut Ctx) -> Result<Json, ToolError> {
    combined(ctx, Some(FactorMode::ElevationFactor))
}

fn run_grid_to_ground(ctx: &mut Ctx) -> Result<Json, ToolError> {
    combined(ctx, Some(FactorMode::GridToGround))
}

fn run_ground_to_grid(ctx: &mut Ctx) -> Result<Json, ToolError> {
    combined(ctx, Some(FactorMode::GroundToGrid))
}

fn run_combined(ctx: &mut Ctx) -> Result<Json, ToolError> {
    combined(ctx, None)
}

fn combined(ctx: &mut Ctx, mode: Option<FactorMode>) -> Result<Json, ToolError> {
    // The elevation factor alone has no grid scale factor to read.
    let k = match mode {
        Some(FactorMode::ElevationFactor) => 1.0,
        _ => ctx.number("grid_scale")?.expect("required"),
    };
    let m = unit(QT::Length, "m");
    let r = ctx.quantity("radius")?.map_or(6_372_000.0, |q| q.to(m));
    if !(1_000_000.0..=10_000_000.0).contains(&r) {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "The Earth radius must be between 1,000 km and 10,000 km.",
        )
        .at("/radius"));
    }
    let heights = (
        ctx.quantity("ellipsoid_height")?,
        ctx.quantity("elevation")?,
        ctx.quantity("geoid_height")?,
    );
    let height_unit = heights.0.or(heights.1).map(|q| q.unit);
    let h = match heights {
        (Some(h), None, None) => h.to(m),
        (None, Some(e), Some(n)) => e.to(m) + n.to(m),
        (None, Some(e), None) => {
            ctx.warnings.push(Warning::new(
                "ORTHOMETRIC_AS_ELLIPSOIDAL",
                "No geoid height was given, so the elevation was used as the ellipsoid height. In the conterminous US this makes the elevation factor too small by up to about 5 ppm.",
            ));
            e.to(m)
        }
        _ => {
            return Err(ToolError::invalid(
                "/ellipsoid_height",
                "Give the ellipsoid height, or the elevation (with the geoid height).",
            ));
        }
    };
    let ef = r / (r + h);
    let cf = k * ef;
    let fmt = ctx.options.format;
    let n = move |x: f64, d: u8| gp_base::display::number(x, Precision::Decimals(d), fmt);
    if mode == Some(FactorMode::ElevationFactor) {
        let u = height_unit.expect("a height was given");
        if ctx.explaining() {
            ctx.step(
                "Ellipsoid height",
                "h = H + N, or the ellipsoid height as entered",
                match heights {
                    (None, Some(e), Some(g)) => {
                        format!("{} m + {} m", n(e.to(m), 3), n(g.to(m), 3))
                    }
                    _ => format!("{} m", n(h, 3)),
                },
                format!("{} m", n(h, 3)),
            );
            ctx.step(
                "Elevation factor",
                "EF = R / (R + h)",
                format!("{} m / ({} m + {} m)", n(r, 0), n(r, 0), n(h, 3)),
                n(ef, 8),
            );
        }
        return Ok(Json::obj(vec![
            ("elevation_factor", Json::Num(ef)),
            (
                "ellipsoid_height",
                ctx.emit("ellipsoid_height", Q { value: h, unit: m }, u),
            ),
        ]));
    }
    if ctx.explaining() {
        ctx.step(
            "Elevation factor",
            "EF = R / (R + h)",
            format!("{} m / ({} m + {} m)", n(r, 0), n(r, 0), n(h, 3)),
            n(ef, 8),
        );
        ctx.step(
            "Combined factor",
            "CF = grid scale factor × elevation factor",
            format!("{} × {}", n(k, 8), n(ef, 8)),
            n(cf, 8),
        );
    }
    if let Some(mode) = mode {
        let to_ground = mode == FactorMode::GridToGround;
        let (given, found) = if to_ground {
            ("grid_distance", "ground_distance")
        } else {
            ("ground_distance", "grid_distance")
        };
        let g = ctx.req_quantity(given)?;
        let converted = Q {
            value: if to_ground {
                g.value / cf
            } else {
                g.value * cf
            },
            unit: g.unit,
        };
        if ctx.explaining() {
            let shown =
                |x: f64| gp_base::display::quantity(x, g.unit.symbol, Precision::Decimals(3), fmt);
            ctx.step(
                if to_ground {
                    "Ground distance"
                } else {
                    "Grid distance"
                },
                if to_ground {
                    "ground = grid ÷ CF"
                } else {
                    "grid = ground × CF"
                },
                format!(
                    "{} {} {}",
                    shown(g.value),
                    if to_ground { "÷" } else { "×" },
                    n(cf, 8)
                ),
                shown(converted.value),
            );
        }
        return Ok(Json::obj(vec![
            (found, ctx.emit(found, converted, g.unit)),
            (given, ctx.emit(given, g, g.unit)),
            ("combined_factor", Json::Num(cf)),
            ("elevation_factor", Json::Num(ef)),
        ]));
    }
    let mut out = vec![
        ("combined_factor", Json::Num(cf)),
        ("elevation_factor", Json::Num(ef)),
    ];
    match (
        ctx.quantity("ground_distance")?,
        ctx.quantity("grid_distance")?,
    ) {
        (Some(g), None) => {
            out.push((
                "grid_distance",
                ctx.emit(
                    "grid_distance",
                    Q {
                        value: g.value * cf,
                        unit: g.unit,
                    },
                    g.unit,
                ),
            ));
            out.push(("ground_distance", ctx.emit("ground_distance", g, g.unit)));
        }
        (None, Some(g)) => {
            out.push(("grid_distance", ctx.emit("grid_distance", g, g.unit)));
            out.push((
                "ground_distance",
                ctx.emit(
                    "ground_distance",
                    Q {
                        value: g.value / cf,
                        unit: g.unit,
                    },
                    g.unit,
                ),
            ));
        }
        (None, None) => {}
        _ => {
            return Err(ToolError::invalid(
                "/grid_distance",
                "Give a ground distance or a grid distance, not both.",
            ));
        }
    }
    Ok(Json::obj(out))
}

pub static TOOLS: &[&ToolDef] = &[
    &edm::EDM_CORRECTION,
    &gnss::RTK_BUDGET,
    &gnss::OPUS_PLAN,
    &gnss::ANTENNA_HEIGHT,
    &dop::DOP,
    &gnss::ALTA_RPP,
    &localize::LOCALIZATION,
    &lsq::LEAST_SQUARES,
    &direction::PARSE,
    &direction::AZIMUTH_BEARING,
    &direction::DEFLECTION,
    &INVERSE,
    &FORWARD,
    &radial::SIDESHOTS,
    &TRAVERSE,
    &BOWDITCH,
    &TRANSIT,
    &CRANDALL,
    &AREA,
    &CIRCULAR_CURVE,
    &DEGREE_OF_CURVE,
    &CURVE_STATIONING,
    &VERTICAL_CURVE,
    &VC_TURNING_POINT,
    &VC_ELEVATIONS,
    &layout::CURVE_LAYOUT,
    &vcurve::UNEQUAL,
    &spiral::SPIRAL,
    &spiral::SPIRAL_CURVE_SPIRAL,
    &sight::SIGHT_DISTANCE,
    &profile::PROFILE_GRADES,
    &AVERAGE_END_AREA,
    &PRISMOIDAL,
    &SHRINK_SWELL,
    &HAUL_LOADS,
    &grade::GRADE,
    &grade::RISE_RUN,
    &staking::SLOPE_STAKE,
    &section::SECTION_AREA,
    &borrow::BORROW_PIT,
    &borrow::FOUR_POINT_AVERAGE,
    &stockpile::STOCKPILE,
    &stockpile::SOLID,
    &COMBINED_FACTOR,
    &ELEVATION_FACTOR,
    &GRID_TO_GROUND,
    &GROUND_TO_GRID,
    &reduction::SLOPE,
    &reduction::TWO_FACE_MEAN,
    &reduction::CURVATURE,
    &reduction::STADIA,
    &reduction::INACCESSIBLE,
    &reduction::OFFSET,
    &reduction::DISTANCE_OFFSET,
    &reduction::ANGLE_OFFSET,
    &intersect::INTERSECTION,
    &intersect::BEARING_BEARING,
    &intersect::BEARING_DISTANCE,
    &intersect::DISTANCE_DISTANCE,
    &intersect::RESECTION,
    &closure::ANGULAR,
    &stationing::STATION_OFFSET,
    &helmert::HELMERT_3D_FIT,
    &levelnet::LEVEL_NETWORK,
    &partition::AREA_PARTITION,
    &stationing::PERPENDICULAR_FOOT,
    &stationing::POINT_FROM_STATION_OFFSET,
    &leveling::LEVEL_RUN,
    &leveling::LEVEL_ADJUST,
    &land::LEGACY_UNITS,
    &land::DEED_PARSE,
    &land::DEED_PLOT,
    &land::PLSS_PARSE,
    &land::BASIS_ROTATION,
    &astro::POLARIS_AZIMUTH,
    &astro::SOLAR_AZIMUTH,
];

pub static REGISTRY: Registry = Registry {
    module: "survey",
    tools: TOOLS,
};

gp_base::export_module!("survey", REGISTRY);
