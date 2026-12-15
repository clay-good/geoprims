//! GNSS heights in South Africa to Land Levelling Datum heights and back by
//! CD:NGI's SAGEOID2010 hybrid geoid (add-international-grids,
//! geodesy/national-grids, "Canada, Europe, and the other national paths":
//! "Hartebeesthoek94 Lo zones with SAGEOID2010"). The interpolation is in
//! gp_geo::vgrid, and the run is the shared one in `height`.

use crate::height::{self, HeightGrid};
use gp_base::ErrorCode;
use gp_base::error::ToolError;
use gp_base::json::Json;
use gp_base::tool::{Ctx, Example, Field, Kind, Layer, Precision, Reference, Related, ToolDef};
use gp_base::units::Quantity as QT;

pub const SAGEOID2010_ID: &str = "sageoid2010";
pub const SAGEOID2010_VERSION: &str = "2010";
const FILE: &str = "sageoid2010.grid";

const NOTICE: &str = "Derived from SAGEOID2010 by the Chief Directorate: National Geospatial Information (CD:NGI), South Africa, licensed under CC BY 4.0.";
const ACCURACY: &str = "Chandler and Merry estimate SAGEOID2010 at 7 cm for turning a GNSS height into a Land Levelling Datum height: the standard deviation at 39 benchmarks measured after the model was built, where the worst was 28 cm, near Port Shepstone. This tool agrees with PROJ 9.9.0 applying the same grid within 0.01 µm at 5,000 random points.";

const CHANDLER_MERRY: Reference = Reference {
    title: "The South African Geoid 2010: SAGEOID10",
    issuer: "G. Chandler and C. L. Merry, PositionIT",
    year: 2010,
    edition: "PositionIT, June 2010, pp. 29-33",
    locator: "Validation, Table 2: 39 independent GPS/levelling benchmarks, standard deviation 7 cm, maximum 28 cm near Port Shepstone; Final hybrid geoid model: the 2.5' grid from 35°S to 22°S and 16°E to 33°E, SAGEOID2010.dat; Release notes: TrigNet's ITRF2005 heights to the Land Levelling Datum, valid only within South Africa's borders",
    url: "https://www.isgeoid.polimi.it/Geoid/Africa/SouthAfrica/The%20South%20African.pdf",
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

pub static SAGEOID2010: ToolDef = ToolDef {
    id: "geodesy.height.sageoid2010",
    title: "South African heights by SAGEOID2010",
    summary: "Turns a GNSS ellipsoidal height in South Africa into a Land Levelling Datum height, or back, by CD:NGI's SAGEOID2010 geoid, which its authors put at 7 cm.",
    aliases: &[
        "SAGEOID10",
        "South Africa geoid",
        "GPS height to LLD",
        "SA Land Levelling Datum height",
    ],
    keywords: &[
        "SAGEOID2010",
        "SAGEOID10",
        "South Africa",
        "Land Levelling Datum",
        "LLD",
        "TrigNet",
        "geoid",
        "orthometric height",
    ],
    inputs: &[
        Field::new(
            "lat",
            "Latitude",
            "North positive, so South Africa is negative, like -25.75",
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
            "East positive, like 28.19",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .precision(Precision::Decimals(9))
        .angle_range("[-180,180)"),
        length("height", "Height", "Like 1400 m").required().core(),
        Field::new(
            "from",
            "Height type",
            "ellipsoidal (the default), a GNSS height on TrigNet's frame, or orthometric, a Land Levelling Datum height",
            Kind::Choice(&["ellipsoidal", "orthometric"]),
        )
        .core(),
    ],
    outputs: &[
        length(
            "converted",
            "Converted height",
            "Land Levelling Datum H = h − N, or ellipsoidal h = H + N",
        )
        .precision(Precision::Decimals(3)),
        length(
            "ellipsoidal",
            "Ellipsoidal height h",
            "Above the GRS 80 ellipsoid, on TrigNet's ITRF2005",
        )
        .precision(Precision::Decimals(3)),
        length(
            "orthometric",
            "Land Levelling Datum height H",
            "South Africa's official height above mean sea level",
        )
        .precision(Precision::Decimals(3)),
        length(
            "geoid_height",
            "Geoid height N",
            "SAGEOID2010 here, the geoid above the ellipsoid",
        )
        .precision(Precision::Decimals(3)),
        Field::new(
            "notice",
            "Notice",
            "The attribution CD:NGI's licence requires",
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
    model: "CD:NGI's SAGEOID2010 hybrid geoid (SAGEOID10): geoid heights at 2.5' nodes from 16°E to 33°E and 35°S to 22°S, interpolated bilinearly as PROJ's vgridshift does; H = h − N, and h = H + N the other way",
    accuracy: ACCURACY,
    when_to_use: "Use this to turn a GNSS height in South Africa, from a TrigNet-referenced receiver, into a height on the Land Levelling Datum that South African maps and benchmarks use, or to go back. The generic height tool's global geoid, EGM96, differs from this model by up to about a metre across the grid; this model was fitted to South African benchmarks.",
    limitations: "Chandler and Merry estimate 7 cm, and 28 cm at the worst of their 39 check benchmarks. The model is only valid inside South Africa: the grid covers a larger rectangle, but its correction surface was fitted to South African benchmarks only, and they warn that using it outside the borders could lead to serious errors, so neighbouring countries get an answer here that the model does not stand behind. It was made for heights on TrigNet's ITRF2005 frame; a height on another frame carries that frame's offset into the answer. The height is not moved horizontally, and outside the grid there is no answer.",
    references: &[CHANDLER_MERRY],
    examples: &[Example {
        id: "primary",
        title: "A GNSS height at Pretoria",
        source: "PROJ 9.9.0's vgridshift applying za_cdngi_sageoid2010.tif, the same CD:NGI grid, at 25°45'S 28°11'E",
        input: r#"{"lat":-25.75,"lon":28.19,"height":1400}"#,
    }],
    primary_example: "primary",
    assets: &[SAGEOID2010_ID],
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
    run: run_sageoid2010,
    ..ToolDef::BLANK
};

static GRID: HeightGrid = HeightGrid {
    asset: SAGEOID2010_ID,
    version: SAGEOID2010_VERSION,
    file: FILE,
    tiles: None,
    name: "SAGEOID2010",
    surface: "geoid",
    height: "Land Levelling Datum",
    spacing: "2.5'",
    outside: "The point is outside SAGEOID2010, which covers 16°E to 33°E and 35°S to 22°S, and is only valid inside South Africa.",
    notice: NOTICE,
    accuracy: ACCURACY,
};

fn run_sageoid2010(ctx: &mut Ctx) -> Result<Json, ToolError> {
    height::run(ctx, &GRID)
}
