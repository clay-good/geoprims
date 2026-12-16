//! Operations reference (drone/operations-reference spec) and VLOS guidance
//! (drone/sensors-and-links spec). Every regulatory value comes from the dated
//! reference file `data/regulations.json`; each result carries the not-legal-
//! advice notice with the review date and the authority link.

use gp_base::ErrorCode;
use gp_base::display;
use gp_base::error::{ToolError, Warning};
use gp_base::json::Json;
use gp_base::tool::{
    Assumption, Ctx, Example, Field, Kind, Layer, Precision, Q, Reference, Related, ToolDef,
};
use gp_base::units::{self, Quantity as QT};
use gp_geo::point;

use crate::heights;

pub use gp_base::regulation::{Rule, rule};

fn notice(r: &Rule) -> String {
    format!(
        "Summary of rules as of {}. Not legal advice. Check the current regulation and any waivers, authorizations, or local restrictions: {}",
        r.reviewed, r.url
    )
}

fn legal_status(r: &Rule) -> &'static str {
    match r.status.as_str() {
        "in-force" => "In force",
        "proposed" => "Proposed",
        "guidance" => "Guidance",
        status => panic!("unknown regulation status {status}"),
    }
}

const PART_107: Reference = Reference {
    title: "14 CFR Part 107, Small Unmanned Aircraft Systems",
    issuer: "Federal Aviation Administration",
    year: 2021,
    edition: "eCFR, current text (dated on the page as \"Rules as of\")",
    locator: "§107.51 (operating limitations) and §107.120 (operations over people, category 2)",
    url: "https://www.ecfr.gov/current/title-14/chapter-I/subchapter-F/part-107",
};
const PART_89: Reference = Reference {
    title: "14 CFR Part 89 Remote ID",
    issuer: "Federal Aviation Administration",
    year: 2021,
    edition: "eCFR, current text (dated on the page as \"Rules as of\")",
    locator: "Part 89, Remote Identification of Unmanned Aircraft",
    url: "https://www.ecfr.gov/current/title-14/chapter-I/subchapter-F/part-89",
};
const PART_108: Reference = Reference {
    title: "Normalizing Unmanned Aircraft Systems Beyond Visual Line of Sight Operations",
    issuer: "Federal Aviation Administration and Transportation Security Administration",
    year: 2025,
    edition: "Notice of proposed rulemaking, 90 FR 38212",
    locator: "Docket FAA-2025-1908, published August 7, 2025",
    url: "https://www.federalregister.gov/documents/2025/08/07/2025-14992/normalizing-unmanned-aircraft-systems-beyond-visual-line-of-sight-operations",
};
const EU_947: Reference = Reference {
    title: "Commission Implementing Regulation (EU) 2019/947 on the rules and procedures for the operation of unmanned aircraft",
    issuer: "European Commission",
    year: 2019,
    edition: "Consolidated, as amended by (EU) 2020/639, 2020/746, and 2022/425",
    locator: "Article 4 (open category) and Annex Part A (UAS.OPEN.020, .030, .040: subcategories A1, A2, A3)",
    url: "https://eur-lex.europa.eu/eli/reg_impl/2019/947/oj",
};
const EU_945: Reference = Reference {
    title: "Commission Delegated Regulation (EU) 2019/945 on unmanned aircraft systems and third-country operators",
    issuer: "European Commission",
    year: 2019,
    edition: "Consolidated, as amended by (EU) 2020/1058",
    locator: "Annex Parts 1-6 (class C0 to C4 requirements; C1: under 900 g or under 80 J)",
    url: "https://eur-lex.europa.eu/eli/reg_del/2019/945/oj",
};
const EASA_GUIDE: Reference = Reference {
    title: "Guidelines for UAS operations in the open and specific category",
    issuer: "European Union Aviation Safety Agency",
    year: 2025,
    edition: "Issue 03, 17 July 2025",
    locator: "Part A, chapter I, VLOS distance: ALOS = 327 × CD + 20 m (multirotor), 490 × CD + 30 m (fixed wing); DLOS = 0.3 × ground visibility",
    url: "https://www.easa.europa.eu/en/downloads/139435/en",
};
const EASA_OPEN: Reference = Reference {
    title: "Open category: low risk civil drones",
    issuer: "European Union Aviation Safety Agency",
    year: 2026,
    edition: "Web page, read 2026-10-10",
    locator: "The class label table: C0 and C1, and drones under 250 g without a label, in A1 (can also fly in subcategory A3); C2 in A2 (can also fly in A3); C3, C4, and drones under 25 kg without a label in A3",
    url: "https://www.easa.europa.eu/en/domains/drones-air-mobility/operating-drone/open-category-low-risk-civil-drones",
};
const LBA_GUIDE: Reference = Reference {
    title: "Guidance for Dimensioning of Flight Geography, Contingency Volume and Ground Risk Buffer",
    issuer: "Luftfahrt-Bundesamt (LBA)",
    year: 2024,
    edition: "Revision 1.7, 26 November 2024",
    locator: "Section 7 (DLOS limit: GVmax = 5 km) and section 7.1 (maximum VLOS distance table, valid for 5 km visibility or more)",
    url: "https://www.lba.de/SharedDocs/Downloads/DE/B/B5_UAS/Leitfaden_FG_CV_GRB_eng.pdf?__blob=publicationFile&v=2",
};

fn q(v: f64, qt: QT, s: &str) -> Q {
    Q {
        value: v,
        unit: units::by_symbol(qt, s).expect("registered unit"),
    }
}

const fn qty(
    name: &'static str,
    title: &'static str,
    help: &'static str,
    qt: QT,
    u: &'static str,
) -> Field {
    Field::new(name, title, help, Kind::Quantity { q: qt, unit: u })
}

const fn out(
    name: &'static str,
    title: &'static str,
    help: &'static str,
    qt: QT,
    u: &'static str,
    d: u8,
) -> Field {
    qty(name, title, help, qt, u).precision(Precision::Decimals(d))
}

const fn text(name: &'static str, title: &'static str, help: &'static str, n: usize) -> Field {
    Field::new(name, title, help, Kind::Text { max_len: n })
}

const NOTICE: Field = text(
    "notice",
    "Notice",
    "Rules as of the review date; not legal advice",
    400,
);

// ------------------------------------------------------- Dated rule references

pub static REMOTE_ID_REFERENCE: ToolDef = ToolDef {
    id: "drone.ops.remote-id-reference",
    title: "FAA Remote ID reference",
    summary: "The current Part 89 Remote ID compliance date and authority link, read from the dated regulation file rather than treated as a flight check.",
    aliases: &[
        "drone Remote ID rules",
        "Part 89 Remote ID",
        "FAA Remote ID date",
    ],
    keywords: &[
        "Remote ID",
        "Part 89",
        "compliance",
        "FAA",
        "drone identification",
    ],
    outputs: &[
        text(
            "status",
            "Rule status",
            "Whether the cited rule is in force",
            40,
        ),
        text(
            "effective_date",
            "Compliance date",
            "The date in the dated regulation entry",
            20,
        ),
        text(
            "requirement",
            "What the entry says",
            "A short summary of the dated rule entry",
            300,
        ),
        text("citation", "Citation", "The authority citation", 160),
        NOTICE,
    ],
    model: "A direct rendering of the faa-89-remote-id entry in the dated regulation file; no compliance decision is calculated",
    accuracy: "The text, status, and date come directly from the reviewed Part 89 ledger entry. The tool does no rounding or calculation. Its answer is current only through the review date in the notice, so the linked eCFR remains the authority.",
    when_to_use: "Use this reference when a flight plan, manual, training note, or review needs the FAA Remote ID compliance date and a link to Part 89. It helps confirm which dated authority the plan cites. It does not decide whether a particular aircraft, broadcast module, identification area, or operation complies.",
    limitations: "This page summarizes one dated ledger entry. It does not inspect registration, aircraft equipment, broadcast performance, standard Remote ID hardware, add-on modules, FAA-recognized identification areas, exceptions, deviations, enforcement policy, or local limits. The rule or FAA guidance may have changed since the review date, so open the authority link before relying on it. Not legal advice.",
    references: &[PART_89],
    examples: &[Example {
        id: "primary",
        title: "Current Part 89 entry",
        input: r#"{}"#,
        source: "14 CFR Part 89 entry reviewed in data/regulations.json",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[("value", "status")],
    }],
    related: &[
        Related {
            id: "drone.ops.part107-altitude",
            reason: "next",
        },
        Related {
            id: "drone.ops.part108-proposed-reference",
            reason: "next",
        },
    ],
    sentence: "Remote ID is {status}; the compliance date in this reference is {effective_date}. Not legal advice.",
    run: run_remote_id_reference,
    ..ToolDef::BLANK
};

fn run_remote_id_reference(_: &mut Ctx) -> Result<Json, ToolError> {
    let r = rule("faa-89-remote-id");
    Ok(Json::obj([
        ("status", Json::str(legal_status(&r))),
        ("effective_date", Json::str(r.effective.clone())),
        ("requirement", Json::str(r.meaning.clone())),
        ("citation", Json::str(r.citation.clone())),
        ("notice", Json::str(notice(&r))),
    ]))
}

pub static PART108_PROPOSED_REFERENCE: ToolDef = ToolDef {
    id: "drone.ops.part108-proposed-reference",
    title: "FAA Part 108 proposed-rule reference",
    summary: "The FAA's proposed Part 108 BVLOS rule, clearly labeled proposed and linked to 90 FR 38212; it never acts as a compliance check.",
    aliases: &["Part 108", "BVLOS proposed rule", "FAA BVLOS NPRM"],
    keywords: &[
        "Part 108",
        "BVLOS",
        "proposed",
        "NPRM",
        "90 FR 38212",
        "FAA-2025-1908",
    ],
    outputs: &[
        text(
            "status",
            "Rule status",
            "Proposed until a final rule is published",
            40,
        ),
        text(
            "proposal",
            "What is proposed",
            "A short summary of the dated proposal entry",
            320,
        ),
        text("citation", "Citation", "The Federal Register citation", 220),
        NOTICE,
    ],
    model: "A direct rendering of the faa-108-nprm entry in the dated regulation file; proposed text is not applied as law and no compliance decision is calculated",
    accuracy: "The status, citation, and summary come directly from the reviewed Part 108 NPRM ledger entry. The tool does no calculation or legal interpretation. Its answer is current only through the review date in the notice, so the Federal Register remains the authority.",
    when_to_use: "Use this reference when research, a planning note, or a policy discussion needs the FAA's Part 108 BVLOS proposal and its Federal Register notice. It helps distinguish the proposal from rules that are already in force. It does not provide present operating authority for a flight.",
    limitations: "Part 108 is proposed, not in force as of the shown review date. This page does not summarize every proposed provision, track later docket filings, predict what a final rule will say, or replace current Part 107 requirements, a waiver, an exemption, or another authorization. Check the linked docket for changes before relying on the summary. Not legal advice.",
    references: &[PART_108],
    examples: &[Example {
        id: "primary",
        title: "Current Part 108 proposal status",
        input: r#"{}"#,
        source: "90 FR 38212 entry reviewed in data/regulations.json",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[("value", "status")],
    }],
    related: &[
        Related {
            id: "drone.ops.remote-id-reference",
            reason: "next",
        },
        Related {
            id: "drone.ops.vlos-check",
            reason: "next",
        },
    ],
    sentence: "Part 108 is {status}: {citation}. It is not an in-force compliance rule. Not legal advice.",
    run: run_part108_reference,
    ..ToolDef::BLANK
};

fn run_part108_reference(_: &mut Ctx) -> Result<Json, ToolError> {
    let r = rule("faa-108-nprm");
    Ok(Json::obj([
        ("status", Json::str(legal_status(&r))),
        ("proposal", Json::str(r.meaning.clone())),
        ("citation", Json::str(r.citation.clone())),
        ("notice", Json::str(notice(&r))),
    ]))
}

// ---------------------------------------------------------------- Part 107 altitude

/// The site, for the EGM96 geoid height behind the HAE limit.
const SITE_LAT: Field = Field {
    required: false,
    core: false,
    help: "Of the site, for the geoid: decimal degrees, like 39.7392",
    ..point::lat_field("lat", "Latitude")
};
const SITE_LON: Field = Field {
    required: false,
    core: false,
    help: "Of the site, for the geoid: decimal degrees, like -104.9903",
    ..point::lon_field("lon", "Longitude")
};

pub static PART107_ALTITUDE: ToolDef = ToolDef {
    id: "drone.ops.part107-altitude",
    version: "1.1.0",
    stability: gp_base::tool::Stability::Stable,
    title: "Part 107 maximum altitude",
    summary: "Your maximum altitude under 14 CFR 107.51: 400 ft above ground, or up to 400 ft above a structure when you stay within 400 ft of it, shown above ground, above sea level, and above the ellipsoid.",
    aliases: &[
        "Part 107 altitude limit",
        "drone 400 ft rule",
        "structure exception drone altitude",
        "how high can a drone fly",
    ],
    keywords: &[
        "Part 107",
        "400 feet",
        "AGL",
        "structure",
        "tower",
        "altitude limit",
        "107.51",
    ],
    inputs: &[
        qty(
            "structure_height",
            "Structure height",
            "Above ground, like 300 ft",
            QT::Length,
            "ft",
        )
        .core(),
        qty(
            "structure_distance",
            "Distance from the structure",
            "Horizontal, like 200 ft",
            QT::Length,
            "ft",
        )
        .core(),
        qty(
            "ground_elevation",
            "Ground elevation",
            "Above mean sea level, like 5280 ft",
            QT::Length,
            "ft",
        )
        .core(),
        qty(
            "geoid_height",
            "Geoid height N",
            "Ellipsoid minus MSL here, like -17 m, for the HAE limit",
            QT::Length,
            "m",
        ),
        SITE_LAT,
        SITE_LON,
    ],
    outputs: &[
        out(
            "max_agl",
            "Maximum altitude above ground",
            "400 ft, or the structure's top + 400 ft within 400 ft of it",
            QT::Length,
            "ft",
            0,
        ),
        out(
            "max_msl",
            "Maximum altitude MSL",
            "Ground elevation + limit",
            QT::Length,
            "ft",
            0,
        )
        .optional(),
        out(
            "max_hae",
            "Maximum height above the ellipsoid",
            "MSL limit + geoid height",
            QT::Length,
            "ft",
            0,
        )
        .optional(),
        text(
            "geoid_used",
            "Geoid used",
            "The geoid height N behind the HAE limit, and where it came from",
            200,
        )
        .optional(),
        text("basis", "Why", "Which part of §107.51(b) applies", 300),
        NOTICE,
    ],
    warnings: &["UNIT_ASSUMED", "INPUT_NORMALIZED"],
    model: "14 CFR 107.51(b): 400 ft AGL, unless within a 400 ft radius of a structure and no higher than 400 ft above its immediate uppermost limit",
    accuracy: "Arithmetic on the rule and your inputs. The MSL limit is only as good as the ground elevation you enter. The HAE limit adds the geoid height you enter, or EGM96 at the site you give, interpolated within 0.17 m of the full model; EGM96 itself is good to about 0.5-1 m.",
    when_to_use: "Use this when you fly under Part 107 and want the highest altitude you may reach: 400 ft above the ground in open country, or up to 400 ft above the top of a tower, building, or other structure while you stay within 400 ft of it sideways. Add the ground elevation to get the ceiling above sea level, and the site's latitude and longitude (or a geoid height) for the ellipsoid height a GPS autopilot may use.",
    limitations: "This is the altitude limit of 14 CFR 107.51(b) only. It does not grant airspace access: in Class B, C, D, or surface Class E airspace you still need an FAA authorization, and a waiver, TFR, or local restriction can set a lower or higher limit. Structure height is measured from the ground at its base, so on sloping ground the height above the ground under the drone can differ. The sea-level and ellipsoid figures add your ground elevation and geoid height as entered; a geoid height or a site without a ground elevation is not used. From a site, the geoid is the global EGM96 model, not a national one such as GEOID18, and a geoid height you enter takes its place. It does not look up the ground elevation. It does not cover recreational flying under 49 U.S.C. 44809. Not legal advice.",
    references: &[PART_107, heights::EGM96_REF],
    examples: &[
        Example {
            id: "primary",
            title: "200 ft from a 300 ft tower",
            input: r#"{"structure_height":"300 ft","structure_distance":"200 ft"}"#,
            source: "add-drone-suite altitude scenario: 700 ft AGL (300 + 400)",
        },
        Example {
            id: "denver-hae",
            title: "Open ground at 5,280 ft in Denver, as MSL and HAE",
            input: r#"{"ground_elevation":"5280 ft","lat":39.7392,"lon":-104.9903}"#,
            source: "add-drone-suite MSL scenario: 5,680 ft MSL; EGM96 N = -16.9928 m from GeographicLib GeoidEval 2.x (egm96-15, cubic)",
        },
    ],
    primary_example: "primary",
    assets: &[heights::EGM96_ID],
    visualization: &[Layer {
        kind: "profile-chart",
        map: &[("value", "max_agl")],
    }],
    related: &[
        Related {
            id: "drone.ops.speed-check",
            reason: "next",
        },
        Related {
            id: "drone.sensors.vlos",
            reason: "next",
        },
        Related {
            id: "geodesy.geoid.geoid-height",
            reason: "next",
        },
    ],
    assumptions: &[
        Assumption {
            name: "Standard maximum altitude above ground",
            value: "400",
            unit: "ft",
            source: "cfr-14-107",
        },
        Assumption {
            name: "Structure-exception radius",
            value: "400",
            unit: "ft",
            source: "cfr-14-107",
        },
        Assumption {
            name: "Maximum height above a structure",
            value: "400",
            unit: "ft",
            source: "cfr-14-107",
        },
    ],
    sentence: "You may fly up to {max_agl} above the ground here.{if max_msl > -100000} That is {max_msl} above sea level.{/if} Not legal advice.",
    limits: &[("batchRows", 10_000)],
    run: run_altitude,
    ..ToolDef::BLANK
};

pub static STRUCTURE_ALTITUDE: ToolDef = ToolDef {
    id: "drone.ops.structure-altitude",
    version: "1.1.0",
    stability: gp_base::tool::Stability::Stable,
    title: "Part 107 altitude near a structure",
    summary: "The highest a small drone may fly beside a tower, building, or other structure under 14 CFR 107.51(b): 400 ft above its top when within 400 ft of it.",
    aliases: &[
        "structure exception altitude",
        "tower inspection altitude limit",
        "400 ft above a structure",
    ],
    keywords: &[
        "structure",
        "tower",
        "building",
        "inspection",
        "400 ft",
        "Part 107",
        "107.51",
        "altitude limit",
    ],
    inputs: &[
        PART107_ALTITUDE.inputs[0].required(),
        PART107_ALTITUDE.inputs[1].required(),
        PART107_ALTITUDE.inputs[2],
        PART107_ALTITUDE.inputs[3],
        PART107_ALTITUDE.inputs[4],
        PART107_ALTITUDE.inputs[5],
    ],
    outputs: PART107_ALTITUDE.outputs,
    errors: PART107_ALTITUDE.errors,
    warnings: &["INPUT_NORMALIZED"],
    model: "14 CFR 107.51(b): 400 ft above ground level, or within a 400 ft radius of a structure, 400 ft above the structure's immediate uppermost limit; MSL = ground elevation + the limit above ground; HAE = MSL + N, the geoid height entered or EGM96 at the site",
    accuracy: "The rule's own numbers, from a dated regulatory reference; the heights are as accurate as the structure height and ground elevation entered. From a site, EGM96 is interpolated within 0.17 m of the model, which is good to about 0.5-1 m.",
    when_to_use: "Use this when planning an inspection or a flight beside a tower, a building, a bridge, or a similar structure. Enter the structure's height above the ground and your horizontal distance from it. The tool returns the highest altitude above ground the rule allows there, and says whether the structure exception applies. Add the ground elevation to get the limit as an altitude above mean sea level, and the site's latitude and longitude for the height above the ellipsoid.",
    limitations: "This states the Part 107 altitude rule and nothing else. Controlled airspace, a LAANC ceiling, a temporary flight restriction, or a waiver can set a lower or different limit, and the structure's owner may not allow the flight. The exception follows the structure, so the limit drops back to 400 ft above ground once you are more than 400 ft from it. It is a planning aid, not legal advice.",
    references: PART107_ALTITUDE.references,
    examples: &[
        Example {
            id: "primary",
            title: "250 ft from a 1,150 ft tower",
            input: r#"{"structure_height":"1150 ft","structure_distance":"250 ft"}"#,
            source: "14 CFR 107.51(b): within 400 ft of the structure, 400 ft above its top is 1,550 ft above ground",
        },
        Example {
            id: "denver-hae",
            title: "1,000 ft from a 300 ft mast in Denver, as MSL and HAE",
            input: r#"{"structure_height":"300 ft","structure_distance":"1000 ft","ground_elevation":"5280 ft","lat":39.7392,"lon":-104.9903}"#,
            source: "14 CFR 107.51(b) prints 400 ft above ground beyond the radius: 5,680 ft MSL; EGM96 N = -16.9928 m from GeographicLib GeoidEval (egm96-15, cubic) gives 5,624.25 ft HAE",
        },
    ],
    primary_example: "primary",
    assets: PART107_ALTITUDE.assets,
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "drone.ops.part107-altitude",
            reason: "parent",
        },
        Related {
            id: "drone.mission.facade",
            reason: "next",
        },
        Related {
            id: "drone.mission.orbit",
            reason: "next",
        },
    ],
    assumptions: PART107_ALTITUDE.assumptions,
    sentence: PART107_ALTITUDE.sentence,
    limits: &[("batchRows", 10_000)],
    run: run_structure_altitude,
    ..ToolDef::BLANK
};

fn run_structure_altitude(ctx: &mut Ctx) -> Result<Json, ToolError> {
    altitude(ctx)
}

fn run_altitude(ctx: &mut Ctx) -> Result<Json, ToolError> {
    altitude(ctx)
}

/// The Part 107 altitude limit. The structure operation declares the same
/// inputs with the structure's height and distance required.
fn altitude(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let r = rule("faa-107-altitude");
    let ft = units::by_symbol(QT::Length, "ft").expect("ft");
    let lim = r.value; // ft
    let sh = ctx.quantity("structure_height")?.map(|x| x.to(ft));
    let sd = ctx.quantity("structure_distance")?.map(|x| x.to(ft));
    let (max, basis) = match (sh, sd) {
        (Some(h), Some(d)) => {
            if h < 0.0 || d < 0.0 {
                return Err(ToolError::invalid(
                    if h < 0.0 {
                        "/structure_height"
                    } else {
                        "/structure_distance"
                    },
                    "Structure height and distance cannot be negative.",
                ));
            }
            if d <= lim {
                let m = (h + lim).max(lim);
                (
                    m,
                    format!(
                        "Within {lim} ft of the structure, you may fly up to {lim} ft above its top ({}), per {}. Beyond {lim} ft from it the limit drops back to {lim} ft above the ground.",
                        display::quantity(h, "ft", Precision::Decimals(0), ctx.options.format),
                        r.citation
                    ),
                )
            } else {
                (
                    lim,
                    format!(
                        "You are more than {lim} ft from the structure, so the structure exception does not apply: {lim} ft above the ground, per {}.",
                        r.citation
                    ),
                )
            }
        }
        (None, None) => (
            lim,
            format!("{lim} ft above ground level, per {}.", r.citation),
        ),
        _ => {
            return Err(ToolError::invalid(
                "/structure_distance",
                "Give both the structure height and your distance from it.",
            ));
        }
    };
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |x: f64, d: u8| display::number(x, Precision::Decimals(d), fmt);
        ctx.step(
            "The rule",
            "14 CFR 107.51(b): 400 ft above the ground",
            r.citation.to_owned(),
            format!("{} ft", n(lim, 0)),
        );
        match (sh, sd) {
            (Some(h), Some(d)) if d <= lim => ctx.step(
                "Within the structure's radius",
                "max = structure height + 400 ft",
                format!(
                    "{} ft + {} ft, at {} ft from it",
                    n(h, 0),
                    n(lim, 0),
                    n(d, 0)
                ),
                format!("{} ft", n(max, 0)),
            ),
            (Some(_), Some(d)) => ctx.step(
                "Outside the structure's radius",
                "beyond 400 ft from the structure the exception does not apply",
                format!("{} ft from it, more than {} ft", n(d, 0), n(lim, 0)),
                format!("{} ft", n(max, 0)),
            ),
            _ => ctx.step(
                "No structure given",
                "the plain limit applies",
                format!("{} ft above the ground", n(lim, 0)),
                format!("{} ft", n(max, 0)),
            ),
        }
    }
    let mut o = vec![("max_agl", ctx.out("max_agl", q(max, QT::Length, "ft")))];
    let site = match (ctx.raw("lat").is_some(), ctx.raw("lon").is_some()) {
        (true, true) => Some((point::lat_angle(ctx, "lat")?, point::lon_angle(ctx, "lon")?)),
        (false, false) => None,
        (has_lat, _) => {
            return Err(ToolError::invalid(
                if has_lat { "/lon" } else { "/lat" },
                "Give both the latitude and the longitude of the site, or neither.",
            ));
        }
    };
    if let Some(g) = ctx.quantity("ground_elevation")? {
        if !(-500.0..=9_000.0).contains(&g.base()) {
            return Err(ToolError::invalid(
                "/ground_elevation",
                "A ground elevation must be from -500 to 9,000 m above sea level, like 1,200 ft.",
            ));
        }
        if let Some(n) = ctx.quantity("geoid_height")?
            && !(-120.0..=100.0).contains(&n.base())
        {
            return Err(ToolError::invalid(
                "/geoid_height",
                "A geoid height N must be from -120 to 100 m, like -33.9 m; Earth's runs from about -107 to 86 m.",
            ));
        }
        let msl = g.to(ft) + max;
        o.push(("max_msl", ctx.out("max_msl", q(msl, QT::Length, "ft"))));
        let fmt = ctx.options.format;
        let geoid = match (ctx.quantity("geoid_height")?, site) {
            (Some(n), _) => Some((
                n.base(),
                format!(
                    "N = {} m, as entered{}",
                    display::number(n.base(), Precision::Decimals(3), fmt),
                    if site.is_some() {
                        "; it takes the place of EGM96 at the site"
                    } else {
                        ""
                    }
                ),
            )),
            (None, Some((lat, lon))) => {
                let (n, err) = heights::egm96(ctx, &[(lat, lon)])?;
                Some((
                    n[0],
                    format!(
                        "N = {} m from EGM96 at {}°, {}° (interpolated within {} m of the model)",
                        display::number(n[0], Precision::Decimals(3), fmt),
                        display::number(lat, Precision::Decimals(6), fmt),
                        display::number(lon, Precision::Decimals(6), fmt),
                        display::number(err, Precision::Decimals(3), fmt),
                    ),
                ))
            }
            (None, None) => None,
        };
        if let Some((n, used)) = geoid {
            let hae = q(msl, QT::Length, "ft").base() + n;
            o.push(("max_hae", ctx.out("max_hae", q(hae, QT::Length, "m"))));
            o.push(("geoid_used", Json::str(used)));
        }
    }
    o.push(("basis", Json::str(basis)));
    o.push(("notice", Json::str(notice(&r))));
    Ok(Json::obj(o))
}

// ---------------------------------------------------------------- speed

pub static SPEED_CHECK: ToolDef = ToolDef {
    id: "drone.ops.speed-check",
    stability: gp_base::tool::Stability::Stable,
    title: "Part 107 groundspeed check",
    summary: "Checks your groundspeed, including the wind, against the Part 107 limit of 87 kt (100 mph). A tailwind can push a legal airspeed over the limit.",
    aliases: &["drone speed limit", "Part 107 speed limit", "100 mph drone"],
    keywords: &[
        "speed",
        "groundspeed",
        "87 knots",
        "100 mph",
        "tailwind",
        "107.51",
    ],
    inputs: &[
        qty("airspeed", "Airspeed", "Like 40 mph", QT::Speed, "mph")
            .required()
            .core(),
        qty(
            "tailwind",
            "Tailwind",
            "Along your track, like 15 mph; negative for a headwind",
            QT::Speed,
            "mph",
        )
        .core(),
    ],
    outputs: &[
        out(
            "groundspeed",
            "Groundspeed",
            "Airspeed + tailwind",
            QT::Speed,
            "mph",
            1,
        ),
        out("limit", "Limit", "14 CFR 107.51(a)", QT::Speed, "mph", 0),
        out(
            "margin",
            "Margin",
            "Limit − groundspeed",
            QT::Speed,
            "mph",
            1,
        ),
        text("status", "Status", "Within or over the limit", 40),
        NOTICE,
    ],
    warnings: &["UNIT_ASSUMED"],
    model: "Groundspeed = airspeed + along-track wind, compared with 87 kt",
    accuracy: "Exact for a steady wind along the track.",
    when_to_use: "Use this before a fast flight, or on a windy day, to check your speed against the Part 107 limit of 87 knots, about 100 mph. The rule caps groundspeed, not airspeed, so a strong tailwind can push a drone that is legal in still air over the line. Enter the airspeed and the wind along your track, and it gives the groundspeed, the limit, the margin left, and whether you are within it.",
    limitations: "It adds one steady wind straight along your track; a crosswind, gusts, or wind that changes with height are not modeled. Enter a headwind as a negative number. The airspeed is whatever you give it, and a speed shown in a flight app may already be groundspeed. The check covers only the speed limit in 14 CFR 107.51(a), not other limits, waivers, or local rules, and the current text of the regulation governs.",
    references: &[PART_107],
    examples: &[Example {
        id: "primary",
        title: "90 mph airspeed with a 15 mph tailwind",
        input: r#"{"airspeed":"90 mph","tailwind":"15 mph"}"#,
        source: "14 CFR 107.51(a): 87 kt (100.1 mph) groundspeed",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "gauge",
        map: &[("value", "groundspeed")],
    }],
    related: &[
        Related {
            id: "drone.ops.kinetic-energy",
            reason: "next",
        },
        Related {
            id: "drone.ops.wind-limit",
            reason: "alternative",
        },
        Related {
            id: "drone.ops.part107-altitude",
            reason: "next",
        },
    ],
    assumptions: &[Assumption {
        name: "Maximum groundspeed",
        value: "87",
        unit: "kt",
        source: "cfr-14-107",
    }],
    sentence: "Your groundspeed is {groundspeed}, {status} of {limit}. Not legal advice.",
    limits: &[("batchRows", 10_000)],
    run: run_speed,
    ..ToolDef::BLANK
};

fn run_speed(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let r = rule("faa-107-groundspeed");
    let a = ctx.req_quantity("airspeed")?.base();
    if a < 0.0 {
        return Err(ToolError::invalid(
            "/airspeed",
            "Airspeed cannot be negative.",
        ));
    }
    let gs = a + ctx.quantity("tailwind")?.map_or(0.0, |x| x.base());
    let lim = q(r.value, QT::Speed, "kt").base();
    let mps = |v: f64| q(v, QT::Speed, "m/s");
    Ok(Json::obj(vec![
        ("groundspeed", ctx.out("groundspeed", mps(gs.max(0.0)))),
        ("limit", ctx.out("limit", mps(lim))),
        ("margin", ctx.out("margin", mps(lim - gs))),
        (
            "status",
            Json::str(if gs > lim {
                "over the limit"
            } else {
                "within the limit"
            }),
        ),
        ("notice", Json::str(notice(&r))),
    ]))
}

// ---------------------------------------------------------------- kinetic energy

pub static KINETIC_ENERGY: ToolDef = ToolDef {
    id: "drone.ops.kinetic-energy",
    stability: gp_base::tool::Stability::Stable,
    title: "Drone impact kinetic energy",
    summary: "Kinetic energy ½mv² in joules and foot-pounds, compared with the EASA C1 80 J threshold and the FAA category 2 operations-over-people 11 ft-lb threshold, each cited.",
    aliases: &[
        "drone kinetic energy calculator",
        "C1 80 joules",
        "operations over people 11 ft-lb",
    ],
    keywords: &[
        "kinetic energy",
        "joules",
        "ft-lb",
        "C1",
        "80 J",
        "operations over people",
        "category 2",
    ],
    inputs: &[
        qty("mass", "Mass", "Like 0.9 kg", QT::Mass, "kg")
            .required()
            .core(),
        qty(
            "speed",
            "Speed",
            "Maximum speed, like 19 m/s",
            QT::Speed,
            "m/s",
        )
        .required()
        .core(),
    ],
    outputs: &[
        out("energy", "Kinetic energy", "½·m·v²", QT::Energy, "J", 1),
        out(
            "energy_ft_lbf",
            "Kinetic energy",
            "In foot-pounds",
            QT::Energy,
            "ft*lbf",
            1,
        ),
        text(
            "easa_c1",
            "EASA class C1",
            "Against the 900 g or 80 J criterion",
            300,
        ),
        text(
            "faa_category_2",
            "FAA operations over people, category 2",
            "Against 11 ft-lb",
            300,
        ),
        NOTICE,
    ],
    warnings: &["UNIT_ASSUMED"],
    model: "KE = ½·m·v²; C1 needs MTOM under 900 g or under 80 J transferred in a head-on impact at terminal velocity; category 2 is set by 11 ft-lb of transferred energy",
    accuracy: "Exact kinetic energy. Both regulations judge transferred energy under a test method, so this is a screening value, not a compliance finding.",
    when_to_use: "Use this to screen a drone against the energy limits that some drone rules set. Give its mass and maximum speed, and it works out the kinetic energy in joules and foot-pounds. It then compares that number with the EASA class C1 test of under 900 g or under 80 J, and with the FAA threshold of 11 ft-lb for category 2 operations over people, so you know which way a design leans.",
    limitations: "Kinetic energy here is half the mass times the speed squared, at the speed you enter. Both rules judge the energy passed to a person on impact under a test method, and C1 asks about a head-on impact at terminal velocity, which may not match your top speed. A drone that tumbles, breaks, or has guards can pass on less. So a result under a limit is a screening value, not a compliance finding.",
    references: &[EU_945, PART_107],
    examples: &[Example {
        id: "primary",
        title: "A 0.9 kg drone at 19 m/s",
        input: r#"{"mass":"0.9 kg","speed":"19 m/s"}"#,
        source: "add-drone-suite C1 scenario: 162.5 J, above 80 J",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[("value", "energy")],
    }],
    related: &[
        Related {
            id: "drone.ops.easa-subcategory",
            reason: "next",
        },
        Related {
            id: "drone.ops.speed-check",
            reason: "alternative",
        },
        Related {
            id: "drone.power.max-payload",
            reason: "alternative",
        },
    ],
    assumptions: &[
        Assumption {
            name: "EASA C1 maximum takeoff mass criterion",
            value: "900",
            unit: "g",
            source: "eu-2019-945",
        },
        Assumption {
            name: "EASA C1 transferred-energy criterion",
            value: "80",
            unit: "J",
            source: "eu-2019-945",
        },
        Assumption {
            name: "FAA category 2 transferred-energy threshold",
            value: "11",
            unit: "ft*lbf",
            source: "cfr-14-107",
        },
    ],
    sentence: "At that speed it carries {energy} ({energy_ft_lbf}). Not legal advice.",
    limits: &[("batchRows", 10_000)],
    run: run_ke,
    ..ToolDef::BLANK
};

fn run_ke(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let c1 = rule("easa-c1-energy");
    let cat2 = rule("faa-107-oop-cat2");
    let m = ctx.req_quantity("mass")?.base();
    let v = ctx.req_quantity("speed")?.base();
    if m <= 0.0 || v < 0.0 {
        return Err(ToolError::invalid(
            "/mass",
            "Mass must be positive and speed cannot be negative.",
        ));
    }
    let ke = 0.5 * m * v * v;
    let fmt = ctx.options.format;
    let j = |x: f64| display::quantity(x, "J", Precision::Decimals(1), fmt);
    let easa = if m < 0.9 {
        format!(
            "Under 900 g, so the mass criterion of C1 can be met regardless of energy ({}).",
            c1.citation
        )
    } else if ke < c1.value {
        format!(
            "{} is under {}, the C1 energy criterion ({}).",
            j(ke),
            j(c1.value),
            c1.citation
        )
    } else {
        format!(
            "{} exceeds {} and the mass is 900 g or more, so this drone cannot meet C1, which needs under 900 g or under 80 J ({}).",
            j(ke),
            j(c1.value),
            c1.citation
        )
    };
    let ftlb = q(ke, QT::Energy, "J").to(units::by_symbol(QT::Energy, "ft*lbf").expect("ft*lbf"));
    let faa = format!(
        "{} is {} the {} ft-lb category 2 threshold ({}), which applies to energy transferred on impact, shown by an accepted means of compliance.",
        display::quantity(ftlb, "ft*lbf", Precision::Decimals(1), fmt),
        if ftlb > cat2.value {
            "above"
        } else {
            "at or under"
        },
        cat2.value,
        cat2.citation
    );
    Ok(Json::obj(vec![
        ("energy", ctx.out("energy", q(ke, QT::Energy, "J"))),
        (
            "energy_ft_lbf",
            ctx.out("energy_ft_lbf", q(ke, QT::Energy, "J")),
        ),
        ("easa_c1", Json::str(easa)),
        ("faa_category_2", Json::str(faa)),
        ("notice", Json::str(notice(&c1))),
    ]))
}

// ---------------------------------------------------------------- EASA subcategory

const RULE_ROW: &[Field] = &[
    text("subcategory", "Subcategory", "A1, A2, or A3", 4),
    text("rule", "Rule", "Where you may fly", 300),
];

pub static EASA_SUBCATEGORY: ToolDef = ToolDef {
    id: "drone.ops.easa-subcategory",
    stability: gp_base::tool::Stability::Stable,
    title: "EASA open subcategory",
    summary: "Which EU open-category subcategories (A1, A2, A3) your drone may fly in, from its class mark and mass, with each subcategory's distance rule.",
    aliases: &[
        "EASA A1 A2 A3",
        "which open subcategory",
        "EU drone class C0 C1 C2",
    ],
    keywords: &[
        "EASA",
        "open category",
        "A1",
        "A2",
        "A3",
        "C0",
        "C1",
        "C2",
        "C3",
        "C4",
        "legacy drone",
        "class mark",
    ],
    inputs: &[
        qty("mass", "Takeoff mass", "Like 2 kg", QT::Mass, "kg")
            .required()
            .core(),
        Field::new(
            "class_mark",
            "Class mark",
            "none (legacy or privately built), c0, c1, c2, c3, c4, c5, or c6",
            Kind::Choice(&["none", "c0", "c1", "c2", "c3", "c4", "c5", "c6"]),
        )
        .required()
        .core(),
    ],
    outputs: &[
        text(
            "available",
            "Available subcategories",
            "A1, A2, A3, or none",
            40,
        ),
        Field::new(
            "rules",
            "Rules",
            "Each available subcategory's distance rule",
            Kind::List {
                items: RULE_ROW,
                min: 0,
                max: 3,
            },
        ),
        text("note", "Note", "Class-specific conditions", 400),
        NOTICE,
    ],
    errors: &[ErrorCode::OutOfDomain],
    warnings: &["UNIT_ASSUMED"],
    model: "Regulation (EU) 2019/947 UAS.OPEN.020-.040 and Article 20: A1 for C0, C1, and under-250 g legacy drones; A2 for C2; A3 for C2, C3, C4, and privately built or legacy drones under 25 kg. That a drone allowed in A1 or A2 may also fly under the stricter A3 conditions is EASA's published reading of the open category, not a line of the regulation. C5 and C6 belong to the specific category",
    accuracy: "A summary of the regulation as of the review date; national rules and zones also apply.",
    when_to_use: "Use this when you fly in the EU open category and want to know where your drone may go. Pick its class mark, or none for a legacy or home-built drone, and give its takeoff mass, and it lists the open subcategories it may use, A1, A2, or A3, with the distance rule for each. It also notes conditions tied to the class, so you know which certificate or rule to read next.",
    limitations: "This sums up Regulations (EU) 2019/947 and 2019/945 as of the review date. It trusts the class mark you pick and does not check it against the mass, except that the open category ends at 25 kg and C5 and C6 belong to the specific category. It does not check the height limit, pilot age, geographical zones, or national rules. The current regulation and your national aviation authority govern, not this summary.",
    references: &[EU_947, EU_945, EASA_OPEN],
    examples: &[Example {
        id: "primary",
        title: "A legacy 2 kg drone with no class mark",
        input: r#"{"mass":"2 kg","class_mark":"none"}"#,
        source: "add-drone-suite EASA scenario: A3 only, 150 m from residential, commercial, industrial, or recreational areas",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "drone.ops.kinetic-energy",
            reason: "alternative",
        },
        Related {
            id: "drone.ops.part107-altitude",
            reason: "alternative",
        },
        Related {
            id: "drone.ops.vlos-check",
            reason: "next",
        },
    ],
    assumptions: &[
        Assumption {
            name: "Open-category maximum takeoff mass",
            value: "25",
            unit: "kg",
            source: "eu-2019-947",
        },
        Assumption {
            name: "C0 maximum takeoff mass",
            value: "250",
            unit: "g",
            source: "eu-2019-945",
        },
        Assumption {
            name: "C1 maximum takeoff mass criterion",
            value: "900",
            unit: "g",
            source: "eu-2019-945",
        },
        Assumption {
            name: "C1 transferred-energy criterion",
            value: "80",
            unit: "J",
            source: "eu-2019-945",
        },
        Assumption {
            name: "C2 maximum takeoff mass",
            value: "4",
            unit: "kg",
            source: "eu-2019-945",
        },
        Assumption {
            name: "C3 and C4 maximum takeoff mass",
            value: "25",
            unit: "kg",
            source: "eu-2019-945",
        },
        Assumption {
            name: "Unlabeled-drone A1 mass threshold",
            value: "250",
            unit: "g",
            source: "easa-open-category",
        },
        Assumption {
            name: "A2 horizontal separation",
            value: "30",
            unit: "m",
            source: "eu-2019-947",
        },
        Assumption {
            name: "A2 low-speed horizontal separation",
            value: "5",
            unit: "m",
            source: "eu-2019-947",
        },
        Assumption {
            name: "A3 area separation",
            value: "150",
            unit: "m",
            source: "eu-2019-947",
        },
        Assumption {
            name: "Legacy transition end",
            value: "2024-01-01",
            unit: "ISO date",
            source: "eu-2019-947",
        },
        Assumption {
            name: "National standard-scenario expiration",
            value: "2025-12-31",
            unit: "ISO date",
            source: "eu-2019-947",
        },
    ],
    sentence: "This drone may fly in {available}. Not legal advice.",
    limits: &[("batchRows", 10_000)],
    run: run_easa,
    ..ToolDef::BLANK
};

fn run_easa(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let mtom = rule("easa-open-mtom");
    let sts = rule("easa-sts-national-expiry");
    let m = ctx.req_quantity("mass")?.base();
    if m <= 0.0 {
        return Err(ToolError::invalid("/mass", "Mass must be positive."));
    }
    let class = ctx.choice("class_mark")?.expect("required");
    const A1: (&str, &str) = (
        "A1",
        "Fly over uninvolved people only in passing, never over assemblies of people (C0 and under-250 g drones may overfly uninvolved people; C1 should avoid it).",
    );
    const A2: (&str, &str) = (
        "A2",
        "Keep at least 30 m horizontally from uninvolved people (5 m in low-speed mode); needs the A2 certificate of competency.",
    );
    const A3: (&str, &str) = (
        "A3",
        "Fly where no uninvolved people are endangered, and at least 150 m from residential, commercial, industrial, or recreational areas.",
    );
    if matches!(class, "c5" | "c6") {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            format!("Classes C5 and C6 fly in the specific category under a standard scenario (STS), not the open category. {}.", sts.citation),
        )
        .at("/class_mark"));
    }
    if m >= mtom.value {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            format!("The open category is for drones under 25 kg ({}). This one needs the specific category.", mtom.citation),
        )
        .at("/mass"));
    }
    let (subs, note): (Vec<(&str, &str)>, String) = match class {
        "c0" => (vec![A1, A3], "C0: under 250 g.".into()),
        "c1" => (vec![A1, A3], "C1: under 900 g or under 80 J on impact; needs Remote ID and registration.".into()),
        "c2" => (vec![A2, A3], "C2: under 4 kg; A2 needs the A2 certificate of competency.".into()),
        "c3" | "c4" => (vec![A3], "C3 and C4: under 25 kg, A3 only.".into()),
        _ if m < 0.25 => (vec![A1, A3], "Legacy or privately built drones under 250 g may fly in A1.".into()),
        _ => (
            vec![A3],
            "Legacy drones (no class mark) of 250 g or more fly in A3 only; the transitional A1 and A2 rules for them ended on January 1, 2024.".into(),
        ),
    };
    let available = subs
        .iter()
        .map(|(s, _)| *s)
        .collect::<Vec<_>>()
        .join(" and ");
    Ok(Json::obj(vec![
        ("available", Json::str(available)),
        (
            "rules",
            Json::Arr(
                subs.iter()
                    .map(|(s, r)| {
                        Json::obj([("subcategory", Json::str(*s)), ("rule", Json::str(*r))])
                    })
                    .collect(),
            ),
        ),
        (
            "note",
            Json::str(format!(
                "{note} National standard scenarios expired on December 31, 2025; STS operations need C5 or C6."
            )),
        ),
        ("notice", Json::str(notice(&mtom))),
    ]))
}

// ---------------------------------------------------------------- VLOS

const VLOS_ASSUMPTIONS: &[Assumption] = &[
    Assumption {
        name: "Multirotor ALOS coefficient",
        value: "327",
        unit: "1",
        source: "easa-guidelines",
    },
    Assumption {
        name: "Multirotor ALOS offset",
        value: "20",
        unit: "m",
        source: "easa-guidelines",
    },
    Assumption {
        name: "Fixed-wing ALOS coefficient",
        value: "490",
        unit: "1",
        source: "easa-guidelines",
    },
    Assumption {
        name: "Fixed-wing ALOS offset",
        value: "30",
        unit: "m",
        source: "easa-guidelines",
    },
    Assumption {
        name: "DLOS visibility factor",
        value: "0.3",
        unit: "1",
        source: "easa-guidelines",
    },
    Assumption {
        name: "Recommended minimum ground visibility",
        value: "5",
        unit: "km",
        source: "easa-guidelines",
    },
    Assumption {
        name: "Ground visibility when none is given",
        value: "5",
        unit: "km",
        source: "easa-guidelines",
    },
    Assumption {
        name: "Maximum ground visibility counted for DLOS",
        value: "5",
        unit: "km",
        source: "lba-flight-geography",
    },
];

pub static VLOS: ToolDef = ToolDef {
    id: "drone.sensors.vlos",
    stability: gp_base::tool::Stability::Stable,
    version: "1.2.0",
    title: "Visual line of sight distance",
    summary: "How far you can keep a drone in visual line of sight by EASA guidance: attitude line of sight from its size, detection line of sight from visibility, and the smaller of the two, checked against your farthest point.",
    aliases: &[
        "VLOS calculator",
        "visual line of sight distance",
        "how far can I see my drone",
    ],
    keywords: &[
        "VLOS",
        "ALOS",
        "DLOS",
        "visual line of sight",
        "characteristic dimension",
        "EASA",
    ],
    inputs: &[
        qty(
            "characteristic_dimension",
            "Characteristic dimension",
            "The drone's largest dimension, like 0.35 m",
            QT::Length,
            "m",
        )
        .required()
        .core(),
        Field::new(
            "aircraft_type",
            "Aircraft type",
            "multirotor (default) or fixed-wing",
            Kind::Choice(&["multirotor", "fixed-wing"]),
        )
        .core(),
        qty(
            "ground_visibility",
            "Ground visibility",
            "Like 5 km; EASA recommends at least 5 km",
            QT::Distance,
            "km",
        )
        .core(),
        qty(
            "farthest_distance",
            "Farthest planned point",
            "From the pilot, like 400 m",
            QT::Distance,
            "m",
        )
        .core(),
    ],
    outputs: &[
        out(
            "alos",
            "Attitude line of sight (ALOS)",
            "Where you can still tell the drone's attitude",
            QT::Distance,
            "m",
            0,
        ),
        out(
            "dlos",
            "Detection line of sight (DLOS)",
            "0.3 × ground visibility",
            QT::Distance,
            "m",
            0,
        )
        .optional(),
        out(
            "vlos",
            "VLOS distance",
            "The smaller of ALOS and DLOS",
            QT::Distance,
            "m",
            0,
        ),
        text(
            "mission_status",
            "Mission",
            "Within or beyond VLOS guidance",
            80,
        )
        .optional(),
        out(
            "margin",
            "Margin",
            "VLOS distance − farthest point (negative when beyond)",
            QT::Distance,
            "m",
            0,
        )
        .optional(),
        text(
            "label",
            "Source",
            "EASA guidance; US Part 107 sets no numeric VLOS distance",
            120,
        ),
    ],
    warnings: &[
        "VISIBILITY_BELOW_MINIMUM",
        "NOMINAL_VALUE_USED",
        "INPUT_NORMALIZED",
        "UNIT_ASSUMED",
        "EXPERIMENTAL_TOOL",
    ],
    model: "ALOS = 327·CD + 20 m (multirotor) or 490·CD + 30 m (fixed wing); DLOS = 0.3·GV, with GV counted up to 5 km (LBA); VLOS = min(ALOS, DLOS). EASA recommends a ground visibility of at least 5 km",
    accuracy: "Guidance values for planning, not a guarantee you will see the drone.",
    when_to_use: "Use this when planning a flight you have to keep in sight: it gives the distance at which the aircraft's attitude is still readable, the distance at which it can still be detected in the visibility you have, and the smaller of the two, checked against the farthest point of your planned area.",
    limitations: "These are the EASA guidance formulas for planning, not a promise that you will see the aircraft. They depend on the characteristic dimension you enter and on the visibility, and they say nothing about the sun's position, the background you are looking against, an observer's eyesight, or obstacles in the way. The rule you fly under, and your own judgement in the moment, govern.",
    references: &[EASA_GUIDE, LBA_GUIDE],
    examples: &[Example {
        id: "primary",
        title: "A 0.35 m multirotor with a mission 400 m out",
        input: r#"{"characteristic_dimension":"0.35 m","farthest_distance":"400 m"}"#,
        source: "add-practitioner-essentials VLOS scenario: ALOS 134 m (327 × 0.35 + 20); beyond VLOS guidance by 266 m",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[("value", "vlos")],
    }],
    related: &[
        Related {
            id: "drone.ops.part107-altitude",
            reason: "alternative",
        },
        Related {
            id: "drone.photogrammetry.gsd",
            reason: "alternative",
        },
        Related {
            id: "drone.ops.kinetic-energy",
            reason: "next",
        },
    ],
    assumptions: VLOS_ASSUMPTIONS,
    sentence: "You can keep it in sight to about {vlos}.{if margin < 0} The mission goes {abs(margin)} beyond that.{/if}{if margin >= 0} The mission stays within it.{/if}{warn VISIBILITY_BELOW_MINIMUM} The visibility is below the 5 km EASA recommends.{/warn}",
    limits: &[("batchRows", 10_000)],
    run: run_vlos,
    ..ToolDef::BLANK
};

/// The EASA visual line of sight distances from the `characteristic_dimension`,
/// `aircraft_type`, and `ground_visibility` inputs, with their warnings:
/// (CD, ALOS, counted visibility, DLOS, VLOS), all in meters.
fn vlos_distances(ctx: &mut Ctx) -> Result<(f64, f64, f64, f64, f64), ToolError> {
    let cd = ctx.req_quantity("characteristic_dimension")?.base();
    if cd <= 0.0 {
        return Err(ToolError::invalid(
            "/characteristic_dimension",
            "The characteristic dimension must be positive.",
        ));
    }
    let alos = if ctx.choice("aircraft_type")? == Some("fixed-wing") {
        490.0 * cd + 30.0
    } else {
        327.0 * cd + 20.0
    };
    // EASA recommends a ground visibility of at least 5 km ("which minimum
    // value should be at least 5 km"); the LBA guidance its footnote points
    // to counts at most 5 km ("GVmax = 5 km"), so VLOS never exceeds
    // 0.3 × 5 km = 1,500 m however large the aircraft.
    const GV_5KM: f64 = 5_000.0;
    let gv = match ctx.quantity("ground_visibility")? {
        Some(v) if v.base() > GV_5KM => {
            ctx.warnings.push(
                Warning::new(
                    "INPUT_NORMALIZED",
                    "The ground visibility was counted as 5 km, the most the LBA guidance that EASA points to counts for detection line of sight.",
                )
                .at("/ground_visibility"),
            );
            GV_5KM
        }
        Some(v) => {
            if v.base() < GV_5KM {
                ctx.warnings.push(
                    Warning::new(
                        "VISIBILITY_BELOW_MINIMUM",
                        "The ground visibility is below 5 km, the least EASA recommends for flying within visual line of sight.",
                    )
                    .at("/ground_visibility"),
                );
            }
            v.base()
        }
        None => {
            ctx.warnings.push(Warning::new(
                "NOMINAL_VALUE_USED",
                "No ground visibility was given, so it was taken as 5 km, the least EASA recommends and the most the LBA guidance counts. Enter the actual visibility if it is lower.",
            ));
            GV_5KM
        }
    };
    let dlos = 0.3 * gv;
    Ok((cd, alos, gv, dlos, dlos.min(alos)))
}

fn run_vlos(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let (cd, alos, gv, dlos, vlos) = vlos_distances(ctx)?;
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |x: f64, d: u8| display::number(x, Precision::Decimals(d), fmt);
        ctx.step(
            "Where you can still see the aircraft",
            "ALOS from the characteristic dimension, per the EASA procedure",
            format!("{} m across", n(cd, 2)),
            format!("{} m", n(alos, 0)),
        );
        ctx.step(
            "Where the air is still clear enough",
            "DLOS = 0.3 × ground visibility",
            format!("0.3 × {} m", n(gv, 0)),
            format!("{} m", n(dlos, 0)),
        );
        ctx.step(
            "Visual line of sight",
            "VLOS = the smaller of the two",
            format!("the smaller of {} m and {} m", n(alos, 0), n(dlos, 0)),
            format!("{} m", n(vlos, 0)),
        );
    }
    let m = |v: f64| q(v, QT::Distance, "m");
    let mut o = vec![("alos", ctx.out("alos", m(alos)))];
    o.push(("dlos", ctx.out("dlos", m(dlos))));
    o.push(("vlos", ctx.out("vlos", m(vlos))));
    if let Some(f) = ctx.quantity("farthest_distance")? {
        let gap = f.base() - vlos;
        let show = |x: f64| display::quantity(x, "m", Precision::Decimals(0), ctx.options.format);
        o.push((
            "mission_status",
            Json::str(if gap > 0.0 {
                format!("Beyond VLOS guidance by {}", show(gap))
            } else {
                format!("Within VLOS guidance by {}", show(-gap))
            }),
        ));
        o.push(("margin", ctx.out("margin", m(-gap))));
    }
    o.push((
        "label",
        Json::str("EASA guidance; US Part 107 sets no numeric VLOS distance"),
    ));
    Ok(Json::obj(o))
}

// ---------------------------------------------------------------- wind limit

const NREL_SMALL_WIND: Reference = Reference {
    title: "Small Wind Site Assessment Guidelines",
    issuer: "Olsen, T., and Preus, R., National Renewable Energy Laboratory",
    year: 2015,
    edition: "NREL/TP-5000-63696, September 2015",
    locator: "Section 5.3.2 (the power law V = Vref × (h / href)^α) and Table 1 (textbook wind shear exponents by terrain type)",
    url: "https://docs.nlr.gov/docs/fy15osti/63696.pdf",
};
const NREL_WRAH: Reference = Reference {
    title: "Wind Resource Assessment Handbook",
    issuer: "AWS Scientific, Inc., for the National Renewable Energy Laboratory",
    year: 1997,
    edition: "NREL/SR-440-22223, April 1997",
    locator: "Section 3.1, page 3-3: the power law, and α = 0.143 (the 1/7th power law) over flat, open terrain",
    url: "https://docs.nlr.gov/docs/legosti/fy97/22223.pdf",
};
const NYSERDA_WIND: Reference = Reference {
    title: "Customer Sited Wind Handbook",
    issuer: "New York State Energy Research and Development Authority",
    year: 2010,
    edition: "Final Report 10-08, August 2010",
    locator: "Section 6.2, page 33: 11.7 mph at 100 ft and 12.2 mph at 120 ft give α = 0.230 and 12.0 mph at 110 ft",
    url: "https://www.nyserda.ny.gov/-/media/Project/Nyserda/Files/Publications/Research/Biomass-Solar-Wind/customer-sited-wind-handbook.pdf",
};

/// Terrain classes and their wind shear exponents: open terrain is the 1/7th
/// power law (NREL/SR-440-22223); the others are NREL/TP-5000-63696 Table 1,
/// textbook column.
const TERRAIN: [(&str, f64, &str); 6] = [
    ("water", 0.09, "calm sea"),
    ("open", 1.0 / 7.0, "flat, open terrain"),
    ("crops", 0.19, "crops or tall-grass prairie"),
    ("hedges", 0.24, "scattered trees and hedges"),
    ("suburbs", 0.31, "city suburbs, villages, scattered forests"),
    ("woodland", 0.43, "woodlands"),
];

/// Wind speed at height `h` from a speed `v` measured at `h_ref`, by the power
/// law with exponent `alpha`.
pub fn wind_at_height(v: f64, h_ref: f64, h: f64, alpha: f64) -> f64 {
    v * libm::pow(h / h_ref, alpha)
}

pub static WIND_LIMIT: ToolDef = ToolDef {
    id: "drone.ops.wind-limit",
    version: "1.1.0",
    stability: gp_base::tool::Stability::Stable,
    title: "Wind limit at flying height",
    summary: "The wind and gust at your flying height from a reported wind, by the power law for your terrain, against the drone’s wind rating, with the margin left and your groundspeed into the wind.",
    aliases: &[
        "is it too windy to fly my drone",
        "drone wind limit",
        "wind speed at altitude drone",
        "wind shear power law",
    ],
    keywords: &[
        "wind",
        "gust",
        "wind limit",
        "wind rating",
        "power law",
        "wind shear",
        "flying height",
        "METAR wind",
    ],
    inputs: &[
        qty(
            "wind_speed",
            "Reported wind",
            "Sustained, like 15 kt from a METAR",
            QT::Speed,
            "kt",
        )
        .required()
        .core(),
        qty("gust", "Reported gust", "Like 25 kt", QT::Speed, "kt").core(),
        qty(
            "flying_height",
            "Flying height",
            "Above the ground, like 120 m",
            QT::Length,
            "m",
        )
        .required()
        .core(),
        Field::new(
            "terrain",
            "Terrain",
            "open (default), water, crops, hedges, suburbs, or woodland, like open",
            Kind::Choice(&["open", "water", "crops", "hedges", "suburbs", "woodland"]),
        )
        .core(),
        qty(
            "wind_rating",
            "Drone wind rating",
            "The maker's maximum wind resistance, like 12 m/s",
            QT::Speed,
            "m/s",
        )
        .core(),
        qty(
            "report_height",
            "Report height",
            "Height of the wind report, like 10 m (the default, a METAR's)",
            QT::Length,
            "m",
        ),
        Field::new(
            "exponent",
            "Shear exponent α",
            "Your own exponent instead of the terrain's, like 0.2",
            Kind::Number { min: 0.0, max: 1.0 },
        ),
        qty(
            "airspeed",
            "Maximum airspeed",
            "For the groundspeed into the wind, like 15 m/s",
            QT::Speed,
            "m/s",
        ),
        Field::new(
            "margin",
            "Margin (%)",
            "With the airspeed and no wind rating: share of it held back, like 50",
            Kind::Number {
                min: 0.0,
                max: 99.0,
            },
        ),
    ],
    outputs: &[
        out(
            "wind_at_height",
            "Wind at height",
            "Sustained, by the power law",
            QT::Speed,
            "m/s",
            1,
        ),
        out(
            "gust_at_height",
            "Gust at height",
            "The gust scaled the same way",
            QT::Speed,
            "m/s",
            1,
        )
        .optional(),
        Field::new(
            "exponent",
            "Shear exponent α",
            "For the terrain, or yours",
            Kind::Number { min: 0.0, max: 1.0 },
        )
        .precision(Precision::Decimals(3)),
        out(
            "rating",
            "Wind limit used",
            "The wind rating, or airspeed × (1 − margin)",
            QT::Speed,
            "m/s",
            1,
        ),
        out(
            "margin_to_rating",
            "Margin to the limit",
            "Limit − the stronger of wind and gust at height",
            QT::Speed,
            "m/s",
            1,
        ),
        out(
            "groundspeed_into_wind",
            "Groundspeed into the wind",
            "Maximum airspeed − wind at height",
            QT::Speed,
            "m/s",
            1,
        )
        .optional(),
        text(
            "status",
            "Status",
            "Within, gust over, or over the limit",
            40,
        ),
        text(
            "note",
            "Model",
            "The exponent used and what is not modeled",
            300,
        ),
    ],
    errors: &[ErrorCode::OutOfDomain],
    warnings: &["WIND_EXCEEDS_RATING", "GUST_EXCEEDS_RATING", "UNIT_ASSUMED"],
    model: "Power law V(h) = V_ref × (h / h_ref)^α (NREL/TP-5000-63696, section 5.3.2), with α = 1/7 over open terrain (NREL/SR-440-22223) or the terrain's textbook exponent from NREL Table 1; the gust is scaled by the same factor. Limit = wind rating, or maximum airspeed × (1 − margin); margin = limit − the stronger of wind and gust at height; groundspeed into the wind = maximum airspeed − wind at height",
    accuracy: "The power law is a planning estimate for a steady, well-mixed wind over even terrain. Real profiles vary with stability, time of day, and obstacles; light winds often shear more than the exponent says.",
    when_to_use: "Use this before a flight when the wind is reported at a weather station, usually 10 m above the ground, and you will fly higher, where it blows harder. It estimates the wind and gust at your height for your kind of terrain and sets them against your drone’s wind rating, so you can see the margin, and how fast the drone can still make progress into the wind.",
    limitations: "The power law describes a steady wind over even ground. Near buildings, trees, cliffs, and ridges the wind speeds up, slows down, and turns in ways it does not model, and a gust is a moment, not a profile, so scaling it by the same factor is a rough guide. The terrain exponents are textbook values; a measured profile beats them. A drone's wind rating is the maker's test figure, not a guarantee in turbulence or with a payload.",
    references: &[NREL_SMALL_WIND, NREL_WRAH, NYSERDA_WIND],
    examples: &[Example {
        id: "primary",
        title: "NYSERDA's wind estimate at 110 ft",
        input: r#"{"wind_speed":"11.7 mph","flying_height":"110 ft","report_height":"100 ft","exponent":0.230,"wind_rating":"20 mph"}"#,
        source: "NYSERDA Customer Sited Wind Handbook, section 6.2, page 33: α = 0.230 gives 12.0 mph at 110 ft from 11.7 mph at 100 ft",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "vector-diagram",
        map: &[("wind", "wind_at_height"), ("limit", "rating")],
    }],
    related: &[
        Related {
            id: "aviation.weather.metar-decode",
            reason: "parent",
        },
        Related {
            id: "drone.power.rth-budget",
            reason: "next",
        },
        Related {
            id: "drone.ops.speed-check",
            reason: "alternative",
        },
    ],
    sentence: "At your height the wind is about {wind_at_height}{if gust_at_height > 0}, gusting {gust_at_height}{/if}, against a limit of {rating}.{warn WIND_EXCEEDS_RATING} That is over the limit.{/warn}{warn GUST_EXCEEDS_RATING} The gusts are over the limit.{/warn} Gusts near buildings, trees, and hills are not modeled.",
    assumptions: &[
        Assumption {
            name: "Shear exponent over calm sea",
            value: "0.09",
            unit: "1",
            source: "nrel-small-wind-site",
        },
        Assumption {
            name: "Shear exponent over open terrain",
            value: "1/7",
            unit: "1",
            source: "nrel-wind-resource-handbook",
        },
        Assumption {
            name: "Shear exponent over crops or tall-grass prairie",
            value: "0.19",
            unit: "1",
            source: "nrel-small-wind-site",
        },
        Assumption {
            name: "Shear exponent around scattered trees and hedges",
            value: "0.24",
            unit: "1",
            source: "nrel-small-wind-site",
        },
        Assumption {
            name: "Shear exponent around suburbs and villages",
            value: "0.31",
            unit: "1",
            source: "nrel-small-wind-site",
        },
        Assumption {
            name: "Shear exponent over woodland",
            value: "0.43",
            unit: "1",
            source: "nrel-small-wind-site",
        },
        Assumption {
            name: "Report height when none is given (a METAR's)",
            value: "10",
            unit: "m",
            source: "nrel-small-wind-site",
        },
    ],
    limits: &[("batchRows", 10_000)],
    run: run_wind_limit,
    ..ToolDef::BLANK
};

fn run_wind_limit(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let v = ctx.req_quantity("wind_speed")?.base();
    let gust = ctx.quantity("gust")?.map(|x| x.base());
    let h = ctx.req_quantity("flying_height")?.base();
    let h_ref = ctx.quantity("report_height")?.map_or(10.0, |x| x.base());
    if v < 0.0 || gust.is_some_and(|g| g < v) {
        return Err(ToolError::invalid(
            if v < 0.0 { "/wind_speed" } else { "/gust" },
            "The wind cannot be negative, and a gust is at least the sustained wind.",
        ));
    }
    if h <= 0.0 || h_ref <= 0.0 {
        return Err(ToolError::invalid(
            if h <= 0.0 {
                "/flying_height"
            } else {
                "/report_height"
            },
            "Heights above the ground must be positive.",
        ));
    }
    if h > 1_000.0 || h_ref > 1_000.0 {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "The power law is used here up to 1,000 m above the ground.",
        )
        .at(if h > 1_000.0 {
            "/flying_height"
        } else {
            "/report_height"
        }));
    }
    let terrain = ctx.choice("terrain")?.unwrap_or("open");
    let (_, table_alpha, what) = TERRAIN
        .iter()
        .copied()
        .find(|t| t.0 == terrain)
        .expect("declared choice");
    let own = ctx.number("exponent")?;
    let alpha = own.unwrap_or(table_alpha);
    let airspeed = ctx.quantity("airspeed")?.map(|x| x.base());
    let rating = match (ctx.quantity("wind_rating")?, airspeed) {
        (Some(r), _) => r.base(),
        (None, Some(a)) => match ctx.number("margin")? {
            Some(m) => a * (1.0 - m / 100.0),
            None => {
                return Err(ToolError::invalid(
                    "/margin",
                    "With an airspeed instead of a wind rating, give the margin to hold back.",
                )
                .hint("Example: 50 (fly only in wind up to half the airspeed)"));
            }
        },
        (None, None) => {
            return Err(ToolError::invalid(
                "/wind_rating",
                "Give the drone's wind rating, or its maximum airspeed and a margin.",
            )
            .hint("Example: 12 m/s"));
        }
    };
    if rating <= 0.0 || airspeed.is_some_and(|a| a <= 0.0) {
        return Err(ToolError::invalid(
            "/wind_rating",
            "The wind rating and airspeed must be positive.",
        ));
    }
    let factor = libm::pow(h / h_ref, alpha);
    let w_h = wind_at_height(v, h_ref, h, alpha);
    let g_h = gust.map(|g| wind_at_height(g, h_ref, h, alpha));
    let peak = g_h.unwrap_or(w_h);
    let fmt = ctx.options.format;
    let show = |x: f64| display::quantity(x, "m/s", Precision::Decimals(1), fmt);
    let status = if w_h > rating {
        ctx.warnings.push(
            Warning::new(
                "WIND_EXCEEDS_RATING",
                format!(
                    "The wind at height, {}, is over the {} limit.",
                    show(w_h),
                    show(rating)
                ),
            )
            .at("/wind_speed"),
        );
        "over the limit"
    } else if peak > rating {
        ctx.warnings.push(
            Warning::new(
                "GUST_EXCEEDS_RATING",
                format!(
                    "The gust at height, {}, is over the {} limit, though the sustained wind, {}, is within it.",
                    show(peak),
                    show(rating),
                    show(w_h)
                ),
            )
            .at("/gust"),
        );
        "gusts over the limit"
    } else {
        "within the limit"
    };
    if ctx.explaining() {
        let n = move |x: f64, d: u8| display::number(x, Precision::Decimals(d), fmt);
        ctx.step(
            "Shear exponent",
            "α for the terrain (NREL), or yours",
            if own.is_some() {
                "your exponent".to_owned()
            } else {
                what.to_owned()
            },
            n(alpha, 3),
        );
        ctx.step(
            "Height factor",
            "(flying height / report height)^α",
            format!("({} m / {} m)^{}", n(h, 1), n(h_ref, 1), n(alpha, 3)),
            n(factor, 4),
        );
        ctx.step(
            "Wind at height",
            "reported wind × height factor",
            format!("{} m/s × {}", n(v, 3), n(factor, 4)),
            format!("{} m/s", n(w_h, 1)),
        );
    }
    let mps = |x: f64| q(x, QT::Speed, "m/s");
    let mut o = vec![("wind_at_height", ctx.out("wind_at_height", mps(w_h)))];
    if let Some(g) = g_h {
        o.push(("gust_at_height", ctx.out("gust_at_height", mps(g))));
    }
    o.push(("exponent", Json::Num(alpha)));
    o.push(("rating", ctx.out("rating", mps(rating))));
    o.push((
        "margin_to_rating",
        ctx.out("margin_to_rating", mps(rating - peak)),
    ));
    if let Some(a) = airspeed {
        o.push((
            "groundspeed_into_wind",
            ctx.out("groundspeed_into_wind", mps(a - w_h)),
        ));
    }
    o.push(("status", Json::str(status)));
    o.push((
        "note",
        Json::str(format!(
            "Power law with α = {} ({}). Gusts and turbulence near buildings, trees, and terrain are not modeled.",
            display::number(alpha, Precision::Decimals(3), fmt),
            if own.is_some() { "your exponent" } else { what }
        )),
    ));
    Ok(Json::obj(o))
}

// ---------------------------------------------------------------- VLOS over a mission

const PART_107_31: Reference = Reference {
    title: "14 CFR Part 107, Small Unmanned Aircraft Systems",
    issuer: "Federal Aviation Administration",
    year: 2016,
    edition: "eCFR, current text (dated on the page as \"Rules as of\")",
    locator: "§107.31 Visual line of sight aircraft operation",
    url: "https://www.ecfr.gov/current/title-14/chapter-I/subchapter-F/part-107/subpart-B/section-107.31",
};

const DEG: Field = Field::new(
    "lat",
    "Latitude",
    "Degrees",
    Kind::Quantity {
        q: QT::Angle,
        unit: "deg",
    },
)
.precision(Precision::Decimals(7));
const DEG_LON: Field = Field::new(
    "lon",
    "Longitude",
    "Degrees",
    Kind::Quantity {
        q: QT::Angle,
        unit: "deg",
    },
)
.precision(Precision::Decimals(7));
const WAYPOINT_NO: Field = Field::new(
    "waypoint",
    "Waypoint",
    "Its number in flight order",
    Kind::Number { min: 1.0, max: 1e6 },
)
.precision(Precision::Decimals(0));
const DISTANCE: Field = out(
    "distance",
    "Distance",
    "Geodesic, from the pilot",
    QT::Distance,
    "m",
    1,
);

const VLOS_ROW: &[Field] = &[
    WAYPOINT_NO,
    DEG,
    DEG_LON,
    DISTANCE,
    text("beyond", "Beyond", "yes when past the visual range", 3),
];
const BEYOND_ROW: &[Field] = &[WAYPOINT_NO, DEG, DEG_LON, DISTANCE];
const RING_ROW: &[Field] = &[DEG, DEG_LON];

pub static VLOS_CHECK: ToolDef = ToolDef {
    id: "drone.ops.vlos-check",
    version: "1.1.0",
    stability: gp_base::tool::Stability::Stable,
    title: "Visual line of sight over a mission",
    summary: "Whether every waypoint of a mission stays within your visual range from where you stand: the farthest waypoint, and which ones lie beyond, for 14 CFR 107.31.",
    aliases: &[
        "can I see my drone the whole mission",
        "VLOS check for waypoints",
        "mission visual line of sight",
        "107.31 visual line of sight",
    ],
    keywords: &[
        "VLOS",
        "visual line of sight",
        "107.31",
        "waypoints",
        "visual range",
        "pilot position",
        "range ring",
    ],
    inputs: &[
        Field::new(
            "lat",
            "Pilot latitude",
            "Where you stand, like 40.0",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .angle_range("[-90,90]"),
        Field::new(
            "lon",
            "Pilot longitude",
            "Where you stand, like -105.0",
            Kind::Quantity {
                q: QT::Angle,
                unit: "deg",
            },
        )
        .required()
        .core()
        .angle_range("[-180,180)"),
        Field::new(
            "waypoints",
            "Waypoints",
            "The mission in flight order, like the survey grid's waypoints",
            Kind::List {
                items: crate::mission::CENTER_ROW,
                min: 1,
                max: 20_000,
            },
        )
        .required()
        .core(),
        qty(
            "visual_range",
            "Visual range",
            "How far you can see this drone, like 500 m",
            QT::Distance,
            "m",
        )
        .core(),
        qty(
            "characteristic_dimension",
            "Characteristic dimension",
            "Instead of a range: the drone's largest dimension, like 0.35 m (EASA guidance)",
            QT::Length,
            "m",
        )
        .core(),
        Field::new(
            "aircraft_type",
            "Aircraft type",
            "With the dimension: multirotor (default) or fixed-wing, like multirotor",
            Kind::Choice(&["multirotor", "fixed-wing"]),
        ),
        qty(
            "ground_visibility",
            "Ground visibility",
            "With the dimension, like 5 km",
            QT::Distance,
            "km",
        ),
    ],
    outputs: &[
        out(
            "farthest_distance",
            "Farthest waypoint",
            "Geodesic distance from the pilot",
            QT::Distance,
            "m",
            0,
        ),
        Field::new(
            "farthest_waypoint",
            "Farthest waypoint number",
            "In flight order",
            Kind::Number { min: 1.0, max: 1e6 },
        )
        .precision(Precision::Decimals(0)),
        Field::new(
            "beyond_count",
            "Waypoints beyond",
            "Farther than the visual range",
            Kind::Number { min: 0.0, max: 1e6 },
        )
        .precision(Precision::Decimals(0)),
        out(
            "visual_range_used",
            "Visual range",
            "Entered, or the EASA guidance distance",
            QT::Distance,
            "m",
            0,
        ),
        text(
            "range_basis",
            "Range from",
            "Entered, or EASA guidance for the drone's size",
            120,
        ),
        Field::new(
            "beyond",
            "Beyond the range",
            "Each waypoint past the visual range",
            Kind::List {
                items: BEYOND_ROW,
                min: 0,
                max: 20_000,
            },
        ),
        Field::new(
            "waypoints",
            "Distances",
            "Every waypoint's distance from the pilot",
            Kind::List {
                items: VLOS_ROW,
                min: 0,
                max: 20_000,
            },
        ),
        Field::new(
            "range_ring",
            "Range ring",
            "The visual range around the pilot",
            Kind::List {
                items: RING_ROW,
                min: 0,
                max: 200,
            },
        ),
        NOTICE,
    ],
    errors: &[ErrorCode::InvalidInput, ErrorCode::OutOfDomain],
    warnings: &[
        "BEYOND_VISUAL_RANGE",
        "VISIBILITY_BELOW_MINIMUM",
        "NOMINAL_VALUE_USED",
        "INPUT_NORMALIZED",
        "UNIT_ASSUMED",
    ],
    model: "Geodesic distance from the pilot to each waypoint (WGS84, Karney 2013); a waypoint is beyond when its distance exceeds the visual range, so one exactly on it counts as inside. The range is entered, or taken from the EASA guidance the VLOS distance tool uses: the smaller of ALOS (327 × CD + 20 m multirotor, 490 × CD + 30 m fixed wing) and DLOS (0.3 × ground visibility, counted to 5 km)",
    accuracy: "Distances are exact geodesics on the ellipsoid, horizontal only. Whether you can see the drone depends on light, background, eyesight, and obstacles, which no distance captures.",
    when_to_use: "Use this when you have a mission’s waypoints and want to know whether you can keep the drone in sight from where you will stand: it finds the farthest waypoint and marks the ones past your visual range, so you can move the launch point, add a visual observer, or split the job.",
    limitations: "It measures horizontal distance only, not height, the line of sight over terrain, or anything in the way. 14 CFR 107.31 sets no distance: it asks that you can see the drone well enough to know where it is, its attitude, altitude, and direction, and to watch for traffic, throughout the flight, which is judged on the day. The EASA figures used for a drone's size are planning guidance. Not legal advice.",
    references: &[PART_107_31, EASA_GUIDE, crate::mission::KARNEY],
    examples: &[Example {
        id: "primary",
        title: "A 1.2 km grid seen from its southwest corner, with a 500 m visual range",
        input: r#"{"lat":40.0,"lon":-105.0,"waypoints":[{"lat":40.0009,"lon":-105.0},{"lat":40.0009,"lon":-104.98592},{"lat":40.0027,"lon":-104.98592},{"lat":40.0027,"lon":-105.0}],"visual_range":"500 m"}"#,
        source: "Geodesic distances by GeographicLib GeodSolve: waypoints 2 and 3 lie about 1.2 km out, beyond 500 m",
    }],
    primary_example: "primary",
    visualization: &[
        Layer {
            kind: "polygon",
            map: &[("rings", "range_ring")],
        },
        Layer {
            kind: "line-geodesic",
            map: &[("path", "waypoints")],
        },
        Layer {
            kind: "point",
            map: &[("marks", "beyond")],
        },
    ],
    related: &[
        Related {
            id: "drone.sensors.vlos",
            reason: "parent",
        },
        Related {
            id: "drone.mission.survey-grid",
            reason: "parent",
        },
        Related {
            id: "drone.mission.sorties",
            reason: "alternative",
        },
    ],
    assumptions: VLOS_ASSUMPTIONS,
    sentence: "The farthest waypoint is {farthest_distance} from you.{if beyond_count > 0} {beyond_count} {plural beyond_count \"is\" \"are\"} past your {visual_range_used} range.{/if}{if beyond_count == 0} All are within your {visual_range_used} range.{/if} Seeing the drone is your call on the day. Not legal advice.",
    limits: &[("batchRows", 1_000)],
    run: run_vlos_check,
    ..ToolDef::BLANK
};

fn run_vlos_check(ctx: &mut Ctx) -> Result<Json, ToolError> {
    use geographiclib_rs::{DirectGeodesic, Geodesic, InverseGeodesic};
    let r = rule("faa-107-vlos");
    let deg = units::by_symbol(QT::Angle, "deg").expect("deg");
    let lat = ctx.req_quantity("lat")?.to(deg);
    let lon = ctx.req_quantity("lon")?.to(deg);
    if !(-90.0..=90.0).contains(&lat) {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "Latitude must be between -90° and 90°.",
        )
        .at("/lat"));
    }
    let (range, basis) = match (
        ctx.quantity("visual_range")?,
        ctx.is_set("characteristic_dimension"),
    ) {
        (Some(_), true) => {
            return Err(ToolError::invalid(
                "/characteristic_dimension",
                "Give a visual range or the drone's characteristic dimension, not both.",
            ));
        }
        (Some(v), false) => (v.base(), "Entered".to_owned()),
        (None, true) => {
            let (_, alos, _, dlos, vlos) = vlos_distances(ctx)?;
            (
                vlos,
                format!(
                    "EASA guidance for this drone: the smaller of ALOS {} and DLOS {}",
                    display::quantity(alos, "m", Precision::Decimals(0), ctx.options.format),
                    display::quantity(dlos, "m", Precision::Decimals(0), ctx.options.format)
                ),
            )
        }
        (None, false) => {
            return Err(ToolError::invalid(
                "/visual_range",
                "Give a visual range, or the drone's characteristic dimension for the EASA guidance distance.",
            )
            .hint("Example: 500 m"));
        }
    };
    if !(range > 0.0 && range <= 50_000.0) {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "The visual range must be more than 0 and at most 50 km.",
        )
        .at("/visual_range"));
    }
    let rows = ctx.rows("waypoints")?;
    let geod = Geodesic::wgs84();
    let dj = |v: f64| q(v, QT::Angle, "deg").to_json();
    let mj = |v: f64| q(v, QT::Distance, "m").to_json();
    let (mut far, mut far_i) = (-1.0, 0);
    let mut all = Vec::with_capacity(rows.len());
    let mut beyond = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let la = ctx
            .row_quantity("waypoints", i, row, "lat")?
            .expect("required")
            .to(deg);
        let lo = ctx
            .row_quantity("waypoints", i, row, "lon")?
            .expect("required")
            .to(deg);
        if !(-90.0..=90.0).contains(&la) {
            return Err(ToolError::new(
                ErrorCode::OutOfDomain,
                "Latitude must be between -90° and 90°.",
            )
            .at(&format!("/waypoints/{i}/lat")));
        }
        let d: f64 = geod.inverse(lat, lon, la, lo);
        if d > far {
            (far, far_i) = (d, i);
        }
        // On the ring counts as inside; a micrometer covers the round trip
        // of a point placed on it with the direct problem.
        let out = d > range + 1e-6;
        let wn = Json::Num((i + 1) as f64);
        if out {
            beyond.push(Json::obj([
                ("waypoint", wn.clone()),
                ("lat", dj(la)),
                ("lon", dj(lo)),
                ("distance", mj(d)),
            ]));
        }
        all.push(Json::obj([
            ("waypoint", wn),
            ("lat", dj(la)),
            ("lon", dj(lo)),
            ("distance", mj(d)),
            ("beyond", Json::str(if out { "yes" } else { "no" })),
        ]));
    }
    let n_beyond = beyond.len();
    let fmt = ctx.options.format;
    if n_beyond > 0 {
        ctx.warnings.push(
            Warning::new(
                "BEYOND_VISUAL_RANGE",
                format!(
                    "{n_beyond} of {} waypoints are past the {} visual range; the farthest, waypoint {}, is {} away.",
                    rows.len(),
                    display::quantity(range, "m", Precision::Decimals(0), fmt),
                    far_i + 1,
                    display::quantity(far, "m", Precision::Decimals(0), fmt)
                ),
            )
            .at("/waypoints"),
        );
    }
    let ring: Vec<Json> = (0..72)
        .map(|k| {
            let (la, lo): (f64, f64) = geod.direct(lat, lon, k as f64 * 5.0, range);
            Json::obj([("lat", dj(la)), ("lon", dj(lo))])
        })
        .collect();
    if ctx.explaining() {
        let n = move |x: f64, d: u8| display::number(x, Precision::Decimals(d), fmt);
        ctx.step(
            "Visual range",
            "entered, or EASA guidance for the drone's size",
            basis.clone(),
            format!("{} m", n(range, 0)),
        );
        ctx.step(
            "Waypoints beyond it",
            "geodesic distance from you > visual range",
            format!("{} waypoints checked", rows.len()),
            n(n_beyond as f64, 0),
        );
        ctx.step(
            "Farthest waypoint",
            "the largest geodesic distance from you",
            format!("waypoint {}", far_i + 1),
            format!("{} m", n(far, 0)),
        );
    }
    let m = |v: f64| q(v, QT::Distance, "m");
    Ok(Json::obj(vec![
        ("farthest_distance", ctx.out("farthest_distance", m(far))),
        ("farthest_waypoint", Json::Num((far_i + 1) as f64)),
        ("beyond_count", Json::Num(n_beyond as f64)),
        ("visual_range_used", ctx.out("visual_range_used", m(range))),
        ("range_basis", Json::str(basis)),
        ("beyond", Json::Arr(beyond)),
        ("waypoints", Json::Arr(all)),
        ("range_ring", Json::Arr(ring)),
        ("notice", Json::str(notice(&r))),
    ]))
}
