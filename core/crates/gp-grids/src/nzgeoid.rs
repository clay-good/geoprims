//! GNSS heights in New Zealand to NZVD2016 heights and back by LINZ's
//! NZGeoid2016 quasigeoid (add-international-grids, geodesy/national-grids,
//! "NZGD2000 and its deformation model", and the design's `geodesy.height`
//! group). The interpolation is in gp_geo::vgrid, and the run is the shared
//! one in `height`.

use crate::height::{self, HeightGrid};
use gp_base::ErrorCode;
use gp_base::error::ToolError;
use gp_base::json::Json;
use gp_base::tool::{Ctx, Example, Field, Kind, Layer, Precision, Reference, Related, ToolDef};
use gp_base::units::Quantity as QT;

pub const NZGEOID2016_ID: &str = "nzgeoid2016";
pub const NZGEOID2016_VERSION: &str = "2016";
const FILE: &str = "nzgeoid2016.grid";

const NOTICE: &str =
    "Sourced from the LINZ Data Service and licensed for reuse under the CC BY 4.0 licence.";
const ACCURACY: &str = "LINZ states that NZGeoid2016 is better than 3 cm in urban areas, from comparisons with control marks that have both GNSS and levelling; it was computed from gravity alone. This tool agrees with PROJ 9.9.0 applying the same grid within 0.01 µm at 5,000 random points.";

const LINZ_NZGEOID2016: Reference = Reference {
    title: "New Zealand Quasigeoid 2016 (NZGeoid2016)",
    issuer: "Land Information New Zealand (LINZ)",
    year: 2026,
    edition: "As published, read 2026-12-13",
    locator: "Parameters: coverage 160°E to 170°W and 25°S to 60°S, one arc-minute resolution, expected accuracy better than 3 cm in urban areas from comparisons with marks that have GNSS and levelling; NZGeoid2016 is the reference surface of NZVD2016, computed from a global gravity model, gravity observations and a digital elevation model, without GNSS or levelling",
    url: "https://www.linz.govt.nz/guidance/geodetic-system/coordinate-systems-used-new-zealand/vertical-datums/gravity-and-geoid/new-zealand-quasigeoid-2016-nzgeoid2016",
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

pub static NZGEOID2016: ToolDef = ToolDef {
    id: "geodesy.height.nzgeoid2016",
    title: "New Zealand heights by NZGeoid2016",
    summary: "Turns a GNSS ellipsoidal height in New Zealand into an NZVD2016 height, or back, by LINZ's NZGeoid2016 quasigeoid, which LINZ puts at better than 3 cm in towns.",
    aliases: &[
        "NZGeoid2016",
        "New Zealand geoid",
        "GPS height to NZVD2016",
        "NZVD2016 height",
    ],
    keywords: &[
        "NZGeoid2016",
        "NZVD2016",
        "New Zealand",
        "LINZ",
        "NZGD2000",
        "quasigeoid",
        "height",
    ],
    inputs: &[
        Field::new(
            "lat",
            "Latitude",
            "North positive, so New Zealand is negative, like -41.29",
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
            "East positive, like 174.78",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .precision(Precision::Decimals(9))
        .angle_range("[-180,180)"),
        length("height", "Height", "Like 120 m").required().core(),
        Field::new(
            "from",
            "Height type",
            "ellipsoidal (the default), a GNSS height on NZGD2000, or orthometric, an NZVD2016 height",
            Kind::Choice(&["ellipsoidal", "orthometric"]),
        )
        .core(),
    ],
    outputs: &[
        length(
            "converted",
            "Converted height",
            "NZVD2016 height H = h − N, or ellipsoidal h = H + N",
        )
        .precision(Precision::Decimals(3)),
        length(
            "ellipsoidal",
            "Ellipsoidal height h",
            "Above the GRS 80 ellipsoid, on NZGD2000",
        )
        .precision(Precision::Decimals(3)),
        length(
            "orthometric",
            "NZVD2016 height H",
            "New Zealand's official height, a normal height",
        )
        .precision(Precision::Decimals(3)),
        length(
            "geoid_height",
            "Quasigeoid height N",
            "NZGeoid2016 here, above the ellipsoid",
        )
        .precision(Precision::Decimals(3)),
        Field::new(
            "notice",
            "Notice",
            "The attribution LINZ's licence requires",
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
    model: "LINZ's NZGeoid2016 quasigeoid: heights above GRS 80 at one arc-minute nodes from 160°E to 180° and 60°S to 25°S, interpolated bilinearly as PROJ's vgridshift does; H = h − N, and h = H + N the other way",
    accuracy: ACCURACY,
    when_to_use: "Use this to turn a GNSS height in New Zealand, on NZGD2000, into an NZVD2016 height, the national height New Zealand maps and surveys use, or to go back. The generic height tool's global geoid, EGM96, differs from NZGeoid2016 by up to about 3.3 m across the grid, most of it offshore.",
    limitations: "LINZ states better than 3 cm in urban areas; elsewhere, and offshore, it is less certain, since the model was computed from gravity and checked against marks that are mostly in towns. LINZ's model reaches 170°W, but the grid here, as PROJ-data distributes it, stops at 180°, so the Chatham Islands get no answer. The 13 local vertical datums that predate NZVD2016 need LINZ's relationship grids, which are not here. Heights should be on NZGD2000; a height on another frame carries that frame's offset into the answer. The height is not moved horizontally, and outside the grid there is no answer.",
    references: &[LINZ_NZGEOID2016],
    examples: &[Example {
        id: "primary",
        title: "A GNSS height in Wellington",
        source: "PROJ 9.9.0's vgridshift applying nz_linz_nzgeoid2016.tif, the same LINZ grid, at 41°17.4'S 174°46.8'E",
        input: r#"{"lat":-41.29,"lon":174.78,"height":120}"#,
    }],
    primary_example: "primary",
    assets: &[NZGEOID2016_ID],
    visualization: &[Layer {
        kind: "profile-chart",
        map: &[("value", "converted")],
    }],
    related: &[Related {
        id: "geodesy.height.convert",
        reason: "alternative",
    }],
    sentence: "That is {converted}, with the quasigeoid {geoid_height} above the ellipsoid here.",
    limits: &[("batchRows", 10_000)],
    run: run_nzgeoid2016,
    ..ToolDef::BLANK
};

static GRID: HeightGrid = HeightGrid {
    asset: NZGEOID2016_ID,
    version: NZGEOID2016_VERSION,
    file: FILE,
    tiles: None,
    name: "NZGeoid2016",
    surface: "quasigeoid",
    height: "NZVD2016",
    spacing: "one arc-minute",
    outside: "The point is outside NZGeoid2016 as it is here, 160°E to 180° and 60°S to 25°S; the Chatham Islands are past 180°.",
    notice: NOTICE,
    accuracy: ACCURACY,
};

fn run_nzgeoid2016(ctx: &mut Ctx) -> Result<Json, ToolError> {
    height::run(ctx, &GRID)
}
