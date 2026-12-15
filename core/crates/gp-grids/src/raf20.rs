//! GNSS heights in mainland France to NGF-IGN69 altitudes and back by IGN's
//! RAF20 conversion surface (add-international-grids, geodesy/national-grids,
//! "Canada, Europe, and the other national paths": "RGF93 Lambert-93 with the
//! IGN grids and RAF20"). The interpolation is in gp_geo::vgrid, and the run
//! is the shared one in `height`.

use crate::height::{self, HeightGrid};
use gp_base::ErrorCode;
use gp_base::error::ToolError;
use gp_base::json::Json;
use gp_base::tool::{Ctx, Example, Field, Kind, Layer, Precision, Reference, Related, ToolDef};
use gp_base::units::Quantity as QT;

pub const RAF20_ID: &str = "raf20";
pub const RAF20_VERSION: &str = "2020";
const FILE: &str = "raf20.grid";

const NOTICE: &str = "Derived from RAF20 by IGN France, under the Licence Ouverte (Etalab), last updated 2022-06-09.";
const ACCURACY: &str = "IGN reports that RAF20 differs from about 6,800 independent GNSS/levelling points with a standard deviation of 1 cm. This tool agrees with PROJ 9.9.0 applying the same grid within 0.01 µm at 5,000 random points.";

const ISG_RAF20: Reference = Reference {
    title: "France (RAF20)",
    issuer: "International Service for the Geoid, entry by F. L'Écu (IGN)",
    year: 2021,
    edition: "Geoid repository entry, read 2026-12-13",
    locator: "Description: a hybrid quasi-geoid adapting QGF16 to GNSS/levelling points, 42° to 51.5°N and 5.5°W to 8.5°E at 1.5' of latitude by 2' of longitude, giving the height of the IGN69 reference surface above GRS 80 on RGF93 v2b, assessed at about 6,800 independent GNSS/levelling points with a standard deviation of 1 cm",
    url: "https://isgeoid.polimi.it/Geoid/Europe/France/france20_g.html",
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

pub static RAF20: ToolDef = ToolDef {
    id: "geodesy.height.raf20",
    title: "French IGN69 altitudes by RAF20",
    summary: "Turns a GNSS ellipsoidal height in mainland France into an NGF-IGN69 altitude, or back, by IGN's RAF20 conversion surface, checked by IGN to 1 cm.",
    aliases: &[
        "RAF20",
        "France geoid",
        "GPS height to IGN69",
        "NGF-IGN69 altitude",
        "hauteur ellipsoïdale en altitude",
    ],
    keywords: &[
        "RAF20",
        "IGN69",
        "NGF",
        "France",
        "RGF93",
        "quasi-geoid",
        "altitude",
        "IGN",
    ],
    inputs: &[
        Field::new(
            "lat",
            "Latitude",
            "North positive, like 48.85",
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
            "East positive, so Brittany is negative, like 2.35",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .precision(Precision::Decimals(9))
        .angle_range("[-180,180)"),
        length("height", "Height", "Like 150 m").required().core(),
        Field::new(
            "from",
            "Height type",
            "ellipsoidal (the default), a GNSS height on RGF93, or orthometric, an NGF-IGN69 altitude",
            Kind::Choice(&["ellipsoidal", "orthometric"]),
        )
        .core(),
    ],
    outputs: &[
        length(
            "converted",
            "Converted height",
            "IGN69 altitude H = h − N, or ellipsoidal h = H + N",
        )
        .precision(Precision::Decimals(3)),
        length(
            "ellipsoidal",
            "Ellipsoidal height h",
            "Above the GRS 80 ellipsoid, on RGF93 v2b",
        )
        .precision(Precision::Decimals(3)),
        length(
            "orthometric",
            "IGN69 altitude H",
            "France's official mainland altitude, a normal height",
        )
        .precision(Precision::Decimals(3)),
        length(
            "geoid_height",
            "Height of the IGN69 surface N",
            "RAF20 here, the quasi-geoid above the ellipsoid",
        )
        .precision(Precision::Decimals(3)),
        Field::new(
            "notice",
            "Notice",
            "The attribution IGN's licence requires",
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
    model: "IGN's RAF20 conversion surface: heights of the NGF-IGN69 reference surface above GRS 80 at nodes every 1.5' of latitude and 2' of longitude from 5.5°W to 8.5°E and 42°N to 51.5°N, interpolated bilinearly as PROJ's vgridshift does; H = h − N, and h = H + N the other way",
    accuracy: ACCURACY,
    when_to_use: "Use this to turn a GNSS height in mainland France, on RGF93, into an NGF-IGN69 altitude, the height French maps, plans and benchmarks use, or to go back. The generic height tool's global geoid, EGM96, differs from RAF20 by up to about 1.5 m across the grid; RAF20 was fitted to French levelling.",
    limitations: "IGN reports 1 cm against independent points in mainland France. Corsica uses its own grid, RAC09, and its own altitude system, IGN78, which are not here. The grid is a rectangle, so it also answers over the sea and in neighbouring countries, where the surface was not fitted to French levelling and the answer is not an IGN69 altitude. It is made for heights on RGF93 v2b; heights on another frame carry that frame's offset into the answer. IGN69 altitudes are normal heights, which is why RAF20 is a quasi-geoid. The height is not moved horizontally, and outside the grid there is no answer.",
    references: &[ISG_RAF20],
    examples: &[Example {
        id: "primary",
        title: "A GNSS height in Paris",
        source: "PROJ 9.9.0's vgridshift applying fr_ign_RAF20.tif, the same IGN grid, at 48°51'N 2°21'E",
        input: r#"{"lat":48.85,"lon":2.35,"height":150}"#,
    }],
    primary_example: "primary",
    assets: &[RAF20_ID],
    visualization: &[Layer {
        kind: "profile-chart",
        map: &[("value", "converted")],
    }],
    related: &[Related {
        id: "geodesy.height.convert",
        reason: "alternative",
    }],
    sentence: "That is {converted}, with the IGN69 surface {geoid_height} above the ellipsoid here.",
    limits: &[("batchRows", 10_000)],
    run: run_raf20,
    ..ToolDef::BLANK
};

static GRID: HeightGrid = HeightGrid {
    asset: RAF20_ID,
    version: RAF20_VERSION,
    file: FILE,
    tiles: None,
    name: "RAF20",
    surface: "quasi-geoid",
    height: "IGN69",
    spacing: "1.5' by 2'",
    outside: "The point is outside RAF20, which covers 5.5°W to 8.5°E and 42°N to 51.5°N; Corsica has its own grid, which is not here.",
    notice: NOTICE,
    accuracy: ACCURACY,
};

fn run_raf20(ctx: &mut Ctx) -> Result<Json, ToolError> {
    height::run(ctx, &GRID)
}
