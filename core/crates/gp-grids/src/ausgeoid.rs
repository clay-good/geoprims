//! GNSS heights in Australia to AHD heights and back by Geoscience
//! Australia's AUSGeoid2020 (add-international-grids, geodesy/national-grids,
//! "GDA2020 and AUSGeoid2020"). The grid is served as 10° tiles
//! (tools/data/height-tiles-assets.mjs), the interpolation, which leaves out
//! the grid's offshore no-data nodes as PROJ does, is in gp_geo::vgrid, and
//! the run is the shared one in `height`.

use crate::height::{self, HeightGrid, Tiles};
use gp_base::ErrorCode;
use gp_base::error::ToolError;
use gp_base::json::Json;
use gp_base::tool::{Ctx, Example, Field, Kind, Layer, Precision, Reference, Related, ToolDef};
use gp_base::units::Quantity as QT;

pub const AUSGEOID2020_ID: &str = "ausgeoid2020";
pub const AUSGEOID2020_VERSION: &str = "20180201";

const NOTICE: &str =
    "© Commonwealth of Australia (Geoscience Australia), AUSGeoid2020, licensed under CC BY 4.0.";
const ACCURACY: &str = "EPSG records Geoscience Australia's transformation by AUSGeoid2020 as accurate to 15 cm (operation 8451); GA publishes a separate grid of the model's uncertainty at each place. This tool agrees with PROJ 9.9.0 applying the same grid within 0.01 µm at 5,209 random points with a value, near the shore too, and refuses the 24,791 offshore points PROJ refuses.";

const GA_AUSGEOID2020: Reference = Reference {
    title: "AUSGeoid2020",
    issuer: "Geoscience Australia (GA)",
    year: 2022,
    edition: "Page last updated 2022-09-01, read 2026-12-14",
    locator: "H(AHD) = h − N(AHD); AHD is an onshore datum, so the model should be used only onshore or near the shore; a combined gravimetric and geometric model, the geometric part absorbing the offset between AHD and the quasigeoid, about -0.5 m in the south-west to +0.5 m in the north-east; 1' grids of the separation and of its uncertainty, as ASCII text and NTv2 binary (AUSGeoid2020_20180201.gsb)",
    url: "https://www.ga.gov.au/scientific-topics/positioning-navigation/positioning-australia/geodesy/ahdgm/ausgeoid2020",
};

const EPSG_8451: Reference = Reference {
    title: "GDA2020 to AHD height (1), EPSG coordinate operation 8451",
    issuer: "IOGP, EPSG Geodetic Parameter Dataset, from Geoscience Australia",
    year: 2025,
    edition: "As PROJ 9.9.0's database (EPSG v13.102) carries it",
    locator: "Accuracy 0.15 m; area of use Australia onshore, Christmas Island and the Cocos (Keeling) Islands onshore, 43.7°S to 9.86°S and 96.76°E to 153.69°E; the grid AUSGeoid2020_20180201, with uncertainties in AUSGeoid2020_20180201_error.gsb",
    url: "https://epsg.org/transformation_8451/GDA2020-to-AHD-height-1.html",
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

pub static AUSGEOID2020: ToolDef = ToolDef {
    id: "geodesy.height.ausgeoid2020",
    title: "Australian heights by AUSGeoid2020",
    summary: "Turns a GNSS ellipsoidal height in Australia into an AHD height, or back, by Geoscience Australia's AUSGeoid2020, which EPSG lists at 15 cm.",
    aliases: &[
        "AUSGeoid2020",
        "Australian geoid",
        "GPS height to AHD",
        "AHD height",
    ],
    keywords: &[
        "AUSGeoid2020",
        "AHD",
        "Australian Height Datum",
        "Australia",
        "GDA2020",
        "geoid",
        "height",
    ],
    inputs: &[
        Field::new(
            "lat",
            "Latitude",
            "North positive, so Australia is negative, like -35.3081",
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
            "East positive, like 149.1245",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .precision(Precision::Decimals(9))
        .angle_range("[-180,180)"),
        length("height", "Height", "Like 600 m").required().core(),
        Field::new(
            "from",
            "Height type",
            "ellipsoidal (the default), a GNSS height on GDA2020, or orthometric, an AHD height",
            Kind::Choice(&["ellipsoidal", "orthometric"]),
        )
        .core(),
    ],
    outputs: &[
        length(
            "converted",
            "Converted height",
            "AHD height H = h − N, or ellipsoidal h = H + N",
        )
        .precision(Precision::Decimals(3)),
        length(
            "ellipsoidal",
            "Ellipsoidal height h",
            "Above the GRS 80 ellipsoid, on GDA2020",
        )
        .precision(Precision::Decimals(3)),
        length(
            "orthometric",
            "AHD height H",
            "Australia's official height, the Australian Height Datum",
        )
        .precision(Precision::Decimals(3)),
        length(
            "geoid_height",
            "AHD separation N",
            "AUSGeoid2020 here, the ellipsoid to AHD",
        )
        .precision(Precision::Decimals(3)),
        Field::new(
            "notice",
            "Notice",
            "The attribution GA's CC BY 4.0 licence requires",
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
    model: "Geoscience Australia's AUSGeoid2020: the ellipsoid to AHD separation at one arc-minute nodes from 93°E to 174°E and 61°S to 8°S, with no value offshore, served here as 10° tiles and interpolated bilinearly as PROJ's vgridshift does, a missing node left out and the others reweighted; H = h − N, and h = H + N the other way",
    accuracy: ACCURACY,
    when_to_use: "Use this to turn a GNSS height in Australia, on GDA2020, into an AHD height, the national height Australian maps and surveys use, or to go back. The generic height tool's global geoid, EGM96, differs from AUSGeoid2020 by -3.7 to +0.7 m where AUSGeoid2020 has values, the largest gap at Christmas Island.",
    limitations: "AHD is defined on land, so AUSGeoid2020 has values only on and near the shore; offshore there is no answer, and within one arc-minute of the shore the answer leans on the nodes on land. A height on GDA94 should go through the GDA2020 tool first, which moves heights by about 0.1 m (0.098 m at Alice Springs). The uncertainty GA publishes for each place is not shown here. The height is not moved horizontally, and outside the grid there is no answer.",
    references: &[GA_AUSGEOID2020, EPSG_8451],
    examples: &[Example {
        id: "primary",
        title: "A GNSS height at Parliament House, Canberra",
        source: "PROJ 9.9.0's vgridshift applying au_ga_AUSGeoid2020_20180201.tif, the same GA grid, at 35.3081°S 149.1245°E",
        input: r#"{"lat":-35.3081,"lon":149.1245,"height":600}"#,
    }],
    primary_example: "primary",
    assets: &[AUSGEOID2020_ID],
    visualization: &[Layer {
        kind: "profile-chart",
        map: &[("value", "converted")],
    }],
    related: &[Related {
        id: "geodesy.height.convert",
        reason: "alternative",
    }],
    sentence: "That is {converted}, with AHD {geoid_height} above the ellipsoid here.",
    limits: &[("batchRows", 10_000)],
    run: run_ausgeoid2020,
    ..ToolDef::BLANK
};

/// The tiles tools/data/height-tiles-assets.mjs writes, each listed in
/// assets/registry.json. Squares with no value at all have no tile.
pub static TILES: Tiles = Tiles {
    degrees: 10.0,
    names: &[
        "s50e140", "s40e110", "s40e120", "s40e130", "s40e140", "s40e150", "s30e110", "s30e120",
        "s30e130", "s30e140", "s30e150", "s20e090", "s20e100", "s20e110", "s20e120", "s20e130",
        "s20e140", "s10e100", "s10e140",
    ],
};

static GRID: HeightGrid = HeightGrid {
    asset: AUSGEOID2020_ID,
    version: AUSGEOID2020_VERSION,
    file: "",
    tiles: Some(&TILES),
    name: "AUSGeoid2020",
    surface: "AUSGeoid2020",
    height: "AHD",
    spacing: "one arc-minute",
    outside: "AUSGeoid2020 has no value here: it covers Australia's land and shore from 93°E to 174°E and 61°S to 8°S, and AHD is not defined offshore.",
    notice: NOTICE,
    accuracy: ACCURACY,
};

fn run_ausgeoid2020(ctx: &mut Ctx) -> Result<Json, ToolError> {
    height::run(ctx, &GRID)
}
