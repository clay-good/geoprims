//! GNSS heights in Canada to CGVD2013 heights and back by NRCan's CGG2013a
//! geoid (add-international-grids, geodesy/national-grids, "Canada, Europe,
//! and the other national paths": "CGG2013a heights"). The grid is served as
//! 20° tiles (tools/data/height-tiles-assets.mjs), the interpolation is in
//! gp_geo::vgrid, and the run is the shared one in `height`.

use crate::height::{self, HeightGrid, Tiles};
use gp_base::ErrorCode;
use gp_base::error::ToolError;
use gp_base::json::Json;
use gp_base::tool::{Ctx, Example, Field, Kind, Layer, Precision, Reference, Related, ToolDef};
use gp_base::units::Quantity as QT;

pub const CGG2013A_ID: &str = "cgg2013a";
pub const CGG2013A_VERSION: &str = "2013a";

const NOTICE: &str = "Contains information licensed under the Open Government Licence – Canada; derived from CGG2013a by Natural Resources Canada.";
const ACCURACY: &str = "EPSG records NRCan's transformation by CGG2013a as accurate to 3 cm (operation 9247). This tool agrees with PROJ 9.9.0 applying the same grid within 0.01 µm at 5,000 random points.";

const EPSG_9247: Reference = Reference {
    title: "NAD83(CSRS)v6 to CGVD2013a(2010) height (1), EPSG coordinate operation 9247",
    issuer: "IOGP, EPSG Geodetic Parameter Dataset, from Natural Resources Canada",
    year: 2025,
    edition: "As PROJ 9.9.0's database (EPSG v13.102) carries it",
    locator: "Accuracy 0.03 m; area of use Canada onshore and offshore, 38.21°N to 86.46°N and 141.01°W to 40.73°W; the grid CGG2013an83, applied as a geoid height H = h − N; remark that CGVD2013 heights change with time because CSRS ellipsoidal heights carry glacial isostatic adjustment",
    url: "https://epsg.org/transformation_9247/NAD83-CSRS-v6-to-CGVD2013a-2010-height-1.html",
};

const NRCAN_GPSH: Reference = Reference {
    title: "GPS·H: GNSS ellipsoidal heights to orthometric heights",
    issuer: "Natural Resources Canada (NRCan), Canadian Geodetic Survey",
    year: 2026,
    edition: "As published, read 2026-12-14",
    locator: "Help for GPS·H: applying CGG2013a gives heights directly in CGVD2013; h in NAD83(CSRS) or ITRF; the page footer: use of Canadian Geodetic Survey products and data is subject to the Open Government Licence – Canada",
    url: "https://webapp.csrs-scrs.nrcan-rncan.gc.ca/geod/tools-outils/gpsh.php?locale=en",
};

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

pub static CGG2013A: ToolDef = ToolDef {
    id: "geodesy.height.cgg2013a",
    title: "Canadian heights by CGG2013a",
    summary: "Turns a GNSS ellipsoidal height in Canada into a CGVD2013 height, or back, by NRCan's CGG2013a geoid, which EPSG lists at 3 cm.",
    aliases: &[
        "CGG2013a",
        "Canadian geoid",
        "GPS height to CGVD2013",
        "CGVD2013 height",
    ],
    keywords: &[
        "CGG2013a",
        "CGVD2013",
        "Canada",
        "NRCan",
        "NAD83(CSRS)",
        "geoid",
        "height",
    ],
    inputs: &[
        Field::new(
            "lat",
            "Latitude",
            "North positive, like 45.4215",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .precision(Precision::Decimals(9))
        .angle_range("[-90,90]"),
        Field::new(
            "lon",
            "Longitude",
            "East positive, so Canada is negative, like -75.6972",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .precision(Precision::Decimals(9))
        .angle_range("[-180,180)"),
        length("height", "Height", "Like 100 m").required().core(),
        Field::new(
            "from",
            "Height type",
            "ellipsoidal (the default), a GNSS height on NAD83(CSRS), or orthometric, a CGVD2013 height",
            Kind::Choice(&["ellipsoidal", "orthometric"]),
        )
        .core(),
    ],
    outputs: &[
        length(
            "converted",
            "Converted height",
            "CGVD2013 height H = h − N, or ellipsoidal h = H + N",
        )
        .precision(Precision::Decimals(3)),
        length(
            "ellipsoidal",
            "Ellipsoidal height h",
            "Above the GRS 80 ellipsoid, on NAD83(CSRS)",
        )
        .precision(Precision::Decimals(3)),
        length(
            "orthometric",
            "CGVD2013 height H",
            "Canada's official height since 2013",
        )
        .precision(Precision::Decimals(3)),
        length(
            "geoid_height",
            "Geoid height N",
            "CGG2013a here, above the ellipsoid",
        )
        .precision(Precision::Decimals(3)),
        Field::new(
            "notice",
            "Notice",
            "The attribution the Open Government Licence – Canada requires",
            Kind::Text { max_len: 140 },
        ),
    ],
    errors: &[
        ErrorCode::InvalidInput,
        ErrorCode::OutOfDomain,
        ErrorCode::AssetUnavailable,
        ErrorCode::AssetIntegrity,
    ],
    warnings: &["EXPERIMENTAL_TOOL"],
    model: "NRCan's CGG2013a geoid for NAD83(CSRS): heights above GRS 80 at two arc-minute nodes, served here as 20° tiles over Canada and its waters, interpolated bilinearly as PROJ's vgridshift does; H = h − N, and h = H + N the other way",
    accuracy: ACCURACY,
    when_to_use: "Use this to turn a GNSS height in Canada, on NAD83(CSRS), into a CGVD2013 height, the national height Canada adopted in 2013, or to go back. The generic height tool's global geoid, EGM96, differs from CGG2013a by -5.7 to +4.5 m across the area served, most in the mountains and the Arctic.",
    limitations: "CGVD2013 heights are not CGVD28 heights, the older datum many maps still use; NRCan's grid between the two spans -2.26 to +2.82 m, and that conversion is not here. Heights should be on NAD83(CSRS) at epoch 2010, the epoch EPSG gives; NRCan's velocity grid v7 moves the ground vertically by -0.7 to +2.9 cm a year, so a height at another epoch carries that motion into the answer (the NAD83(CSRS) epoch tool moves it). A height on ITRF or WGS 84 needs NRCan's other CGG2013a grid and carries the frame offset here. Only the 20° tiles that meet Canada and its waters are served, 20°N to 90°N and 160°W to 40°W; outside them there is no answer. The height is not moved horizontally.",
    references: &[EPSG_9247, NRCAN_GPSH],
    examples: &[Example {
        id: "primary",
        title: "A GNSS height on Parliament Hill, Ottawa",
        source: "PROJ 9.9.0's vgridshift applying ca_nrc_CGG2013an83.tif, the same NRCan grid, at 45.4236°N 75.7009°W",
        input: r#"{"lat":45.4236,"lon":-75.7009,"height":100}"#,
    }],
    primary_example: "primary",
    assets: &[CGG2013A_ID],
    visualization: &[Layer {
        kind: "profile-chart",
        map: &[("value", "converted")],
    }],
    related: &[Related {
        id: "geodesy.height.convert",
        reason: "alternative",
    }],
    sentence: "That is {converted}, with the geoid {geoid_height} above the ellipsoid here.",
    limits: &[("batchRows", 10_000)],
    run: run_cgg2013a,
    ..ToolDef::BLANK
};

/// The tiles tools/data/height-tiles-assets.mjs writes, each listed in
/// assets/registry.json.
pub static TILES: Tiles = Tiles {
    degrees: 20.0,
    names: &[
        "n20w160", "n20w140", "n20w120", "n20w100", "n20w080", "n20w060", "n40w160", "n40w140",
        "n40w120", "n40w100", "n40w080", "n40w060", "n60w160", "n60w140", "n60w120", "n60w100",
        "n60w080", "n60w060", "n80w160", "n80w140", "n80w120", "n80w100", "n80w080", "n80w060",
    ],
};

static GRID: HeightGrid = HeightGrid {
    asset: CGG2013A_ID,
    version: CGG2013A_VERSION,
    file: "",
    tiles: Some(&TILES),
    name: "CGG2013a",
    surface: "geoid",
    height: "CGVD2013",
    spacing: "two arc-minute",
    outside: "The point is outside CGG2013a as it is served here, Canada and its waters from 20°N to 90°N and 160°W to 40°W.",
    notice: NOTICE,
    accuracy: ACCURACY,
};

fn run_cgg2013a(ctx: &mut Ctx) -> Result<Json, ToolError> {
    height::run(ctx, &GRID)
}
