//! GNSS field work (add-practitioner-essentials, survey/gnss-field): the
//! expected RTK or PPK precision from a receiver's a mm + b ppm
//! specification, OPUS session planning with the RINEX file name, and the
//! vertical antenna height from a slant measurement.

use gp_base::ErrorCode;
use gp_base::display;
use gp_base::error::ToolError;
use gp_base::json::Json;
use gp_base::tool::{
    Assumption, Ctx, Example, Field, Kind, Layer, Precision, Q, Reference, Related, ToolDef,
};
use gp_base::units::Quantity as QT;
use libm::sqrt;

use crate::unit;

const NGS_OPUS: Reference = Reference {
    title: "OPUS: Online Positioning User Service, About",
    issuer: "NOAA National Geodetic Survey",
    year: 2026,
    edition: "Web page, last modified 2026-09-09",
    locator: "Data requirements: 15 minutes to 48 hours of dual-frequency GPS data at 1 to 30 s; files of 15 minutes to 2 hours processed with RSGPS rapid-static software, 2 to 48 hours with PAGES static software",
    url: "https://geodesy.noaa.gov/OPUS/about.jsp",
};

const NGS_RINEX: Reference = Reference {
    title: "OPUS Projects User Guide: RINEX Files Naming Convention for GNSS Observations",
    issuer: "NOAA National Geodetic Survey",
    year: 2026,
    edition: "Version 2.0",
    locator: "Section 5.1: a four-character mark ID, day of year, UTC start-hour letter (a = 00 through x = 23, or 0 for a 24-hour data set), two-digit year, and observation-file suffix; published example g287009q.23o",
    url: "https://geodesy.noaa.gov/OPUS-Projects/user_guide/section5.1.html",
};

const NGS_ANTENNA: Reference = Reference {
    title: "GPS Antenna Calibration: antenna reference point and slant heights",
    issuer: "NOAA National Geodetic Survey",
    year: 2026,
    edition: "ANTINFO and antenna calibration pages",
    locator: "Heights are to the antenna reference point (ARP); a slant height to a mark on the antenna's edge reduces to vertical by the antenna radius",
    url: "https://geodesy.noaa.gov/ANTCAL/",
};

const IGAGE_I9: Reference = Reference {
    title: "iGage iG9 User Manual",
    issuer: "iGage Mapping Corporation",
    year: 2021,
    edition: "Revision L, May 13, 2021",
    locator: "Page 83: slant-to-vertical equation, 0.07505 m radius, 0.0742 m SHMP offset, and the 2.123 m and 1.569 m worked examples",
    url: "https://igage.com/out/iG9/usermanual/latestversion/iG9_UserManual.pdf",
};

const NSSDA: Reference = Reference {
    title: "Geospatial Positioning Accuracy Standards, Part 3: National Standard for Spatial Data Accuracy",
    issuer: "Federal Geographic Data Committee",
    year: 1998,
    edition: "FGDC-STD-007.3-1998",
    locator: "Appendix 3-A, pages 3-10 and 3-11 (2.4477 horizontal and 1.9600 vertical 95% factors)",
    url: "https://www.fgdc.gov/standards/projects/accuracy/part3/chapter3",
};

const NGS_RT: Reference = Reference {
    title: "User Guidelines for Single Base Real Time GNSS Positioning",
    issuer: "Henning, W., NOAA National Geodetic Survey",
    year: 2014,
    edition: "Version 3.1, April 2014",
    locator: "Page 25 (the baseline-dependent error: most manufacturers specify 1 ppm) and the localization section (stated RT accuracies such as 1 cm + 1 ppm horizontal at one sigma)",
    url: "https://geodesy.noaa.gov/PUBS_LIB/UserGuidelinesForSingleBaseRealTimeGNSSPositioningv.3.1APR2014-1.pdf",
};

const TERSUS_LONG_RTK: Reference = Reference {
    title: "How does Tersus handle long-range single baseline RTK positioning?",
    issuer: "Tersus GNSS Inc.",
    year: 2023,
    edition: "Technical blog, April 6, 2023",
    locator: "Oscar receiver worked example: at a 40 km baseline, 8 mm + 1 ppm horizontal gives 48 mm and 15 mm + 1 ppm vertical gives 55 mm",
    url: "https://www.tersus-gnss.com/tech_blog/how-does-tersus-handle-long-range-single-baseline-rtk-positioning",
};

const fn mm(name: &'static str, title: &'static str, help: &'static str) -> Field {
    Field::new(
        name,
        title,
        help,
        Kind::Quantity {
            q: QT::Length,
            unit: "mm",
        },
    )
}

// ---------------------------------------------------------------- RTK/PPK budget

pub static RTK_BUDGET: ToolDef = ToolDef {
    id: "survey.gnss.rtk-budget",
    version: "1.2.0",
    stability: gp_base::tool::Stability::Stable,
    title: "RTK and PPK precision budget",
    summary: "The precision a receiver's a mm + b ppm specification promises over your baseline, horizontal and vertical, scaled to a confidence level and compared with your target.",
    aliases: &[
        "RTK accuracy calculator",
        "mm plus ppm",
        "baseline ppm error",
        "PPK precision",
    ],
    keywords: &[
        "RTK",
        "PPK",
        "ppm",
        "baseline",
        "precision",
        "GNSS",
        "receiver specification",
    ],
    inputs: &[
        mm("h_constant", "Horizontal a", "The constant term, like 8 mm")
            .required()
            .core(),
        Field::new(
            "h_ppm",
            "Horizontal b",
            "Parts per million of the baseline, like 1",
            Kind::Number {
                min: 0.0,
                max: 1000.0,
            },
        )
        .required()
        .core(),
        Field::new(
            "baseline",
            "Baseline",
            "Distance to the base or network, like 15 km",
            Kind::Quantity {
                q: QT::Distance,
                unit: "km",
            },
        )
        .required()
        .core(),
        mm(
            "target",
            "Your target",
            "Horizontal, at the confidence chosen, like 30 mm",
        )
        .core(),
        Field::new(
            "confidence",
            "Confidence",
            "1sigma (the default, as specifications state), 95 (2.4477σ horizontal, 1.96σ vertical)",
            Kind::Choice(&["1sigma", "95"]),
        )
        .core(),
        mm("v_constant", "Vertical a", "Like 15 mm"),
        Field::new(
            "v_ppm",
            "Vertical b",
            "Like 1",
            Kind::Number {
                min: 0.0,
                max: 1000.0,
            },
        ),
    ],
    outputs: &[
        mm(
            "horizontal",
            "Horizontal precision",
            "a + b × baseline, at the confidence chosen",
        )
        .precision(Precision::Decimals(1)),
        mm(
            "vertical",
            "Vertical precision",
            "a + b × baseline, at the confidence chosen",
        )
        .precision(Precision::Decimals(1))
        .optional(),
        Field::new(
            "target_status",
            "Against your target",
            "Within, near, or beyond",
            Kind::Text { max_len: 80 },
        )
        .status("threshold", "user")
        .optional(),
    ],
    errors: &[ErrorCode::InvalidInput],
    warnings: &["UNIT_ASSUMED"],
    model: "Precision = a + b × 10⁻⁶ × baseline, the way receiver specifications state it (1σ, ideal conditions); at 95% the horizontal value is multiplied by 2.4477 (the two-dimensional factor) and the vertical by 1.96 (FGDC-STD-007.3-1998, Appendix 3-A)",
    accuracy: "Manufacturer specifications assume open sky, good geometry, and no multipath; field results are often worse. A root-sum-square of the two terms would read lower",
    when_to_use: "Use this when you need to know if an RTK or PPK setup can meet a job's tolerance before you go to the field. Enter the receiver's a mm plus b ppm spec, the baseline to the base or network, and your target. It returns horizontal and, if given, vertical precision as stated or scaled from one sigma to 95%, and says whether you are within, near, or beyond the target.",
    limitations: "The answer is what the maker's spec promises under open sky with good satellite geometry and no multipath. Real work under trees, near buildings, or with poor geometry is often worse. The two terms are added straight, as specs state them. The 95% option assumes the entered terms are one-sigma values; do not apply it to a specification already stated as RMS, 95%, or another confidence basis. The tool does not model antenna height errors, setup errors, or the accuracy of the base coordinates.",
    references: &[NGS_RT, TERSUS_LONG_RTK, NSSDA],
    assumptions: &[
        Assumption {
            name: "Two-dimensional 95% factor",
            value: "2.4477",
            unit: "1",
            source: "fgdc-nssda",
        },
        Assumption {
            name: "One-dimensional 95% factor",
            value: "1.9600",
            unit: "1",
            source: "fgdc-nssda",
        },
    ],
    examples: &[Example {
        id: "primary",
        title: "Tersus Oscar over a 40 km baseline",
        input: r#"{"h_constant":"8 mm","h_ppm":1,"baseline":"40 km","v_constant":"15 mm","v_ppm":1}"#,
        source: "Tersus GNSS technical blog (April 6, 2023): its Oscar receiver example gives 48 mm horizontal and 55 mm vertical over 40 km",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.gnss.opus-plan",
            reason: "alternative",
        },
        Related {
            id: "survey.gnss.antenna-height",
            reason: "next",
        },
        Related {
            id: "survey.gnss.dop",
            reason: "next",
        },
    ],
    sentence: "The spec gives {horizontal} across at this range.",
    limits: &[("batchRows", 10_000)],
    run: run_rtk,
    ..ToolDef::BLANK
};

fn run_rtk(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let m = unit(QT::Length, "m");
    let a = ctx.req_quantity("h_constant")?.to(m);
    let b = ctx.number("h_ppm")?.expect("required");
    let d = ctx.req_quantity("baseline")?.to(m);
    if !a.is_finite() || a < 0.0 {
        return Err(ToolError::invalid(
            "/h_constant",
            "The horizontal constant term must be 0 or more.",
        ));
    }
    if !d.is_finite() || !(0.0..=10_000_000.0).contains(&d) {
        return Err(ToolError::invalid(
            "/baseline",
            "The baseline must be from 0 to 10,000 km.",
        ));
    }
    let ninety_five = ctx.choice("confidence")? == Some("95");
    let (kh, kv) = if ninety_five { (K95, 1.96) } else { (1.0, 1.0) };
    let h = (a + b * 1e-6 * d) * kh;
    let q = |v: f64| Q { value: v, unit: m };
    let mut out = vec![("horizontal", ctx.out("horizontal", q(h)))];
    match (ctx.quantity("v_constant")?, ctx.number("v_ppm")?) {
        (Some(va), Some(vb)) => {
            let va = va.to(m);
            if !va.is_finite() || va < 0.0 {
                return Err(ToolError::invalid(
                    "/v_constant",
                    "The vertical constant term must be 0 or more.",
                ));
            }
            out.push((
                "vertical",
                ctx.out("vertical", q((va + vb * 1e-6 * d) * kv)),
            ));
        }
        (None, None) => {}
        (Some(_), None) => {
            return Err(ToolError::invalid(
                "/v_ppm",
                "Give both vertical terms, or neither.",
            ));
        }
        (None, Some(_)) => {
            return Err(ToolError::invalid(
                "/v_constant",
                "Give both vertical terms, or neither.",
            ));
        }
    }
    if let Some(t) = ctx.quantity("target")? {
        if !t.value.is_finite() || t.to(m) < 0.0 {
            return Err(ToolError::invalid(
                "/target",
                "The target must be 0 or more.",
            ));
        }
        let text = format!(
            "{} target",
            display::quantity(
                t.value,
                t.unit.symbol,
                Precision::Significant(4),
                ctx.options.format
            )
        );
        out.push((
            "target_status",
            Json::str(gp_base::status::threshold(
                h,
                t.to(m),
                gp_base::status::NEAR_MARGIN,
                &text,
            )),
        ));
    }
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |x: f64, dp: u8| display::number(x, Precision::Decimals(dp), fmt);
        ctx.step(
            "Distance term",
            "b × 10⁻⁶ × baseline",
            format!("{} × 10⁻⁶ × {} m", n(b, 2), n(d, 0)),
            format!("{} mm", n(b * 1e-6 * d * 1000.0, 1)),
        );
        ctx.step(
            "Horizontal precision",
            "(a + distance term) × confidence factor",
            format!(
                "({} + {}) mm × {}",
                n(a * 1000.0, 1),
                n(b * 1e-6 * d * 1000.0, 1),
                n(kh, 3)
            ),
            display::quantity(h * 1000.0, "mm", Precision::Decimals(1), fmt),
        );
    }
    Ok(Json::obj(out))
}

// ---------------------------------------------------------------- OPUS planning

/// Day of year of `YYYY-MM-DD`, with the two-digit year.
fn day_of_year(s: &str) -> Option<(u32, u32)> {
    let t = s.trim();
    let (y, rest) = t.split_once('-')?;
    let (mo, d) = rest.split_once('-')?;
    let (y, mo, d): (u32, u32, u32) = (y.parse().ok()?, mo.parse().ok()?, d.parse().ok()?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let lens = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1980..=2079).contains(&y) || !(1..=12).contains(&mo) || d == 0 || d > lens[mo as usize - 1]
    {
        return None;
    }
    Some((lens[..mo as usize - 1].iter().sum::<u32>() + d, y % 100))
}

pub static OPUS_PLAN: ToolDef = ToolDef {
    id: "survey.gnss.opus-plan",
    version: "1.1.0",
    stability: gp_base::tool::Stability::Stable,
    title: "OPUS session planning",
    summary: "Which NGS OPUS processing a planned GNSS session gets (rapid-static or static), whether its length qualifies, and the RINEX file name for the day.",
    aliases: &[
        "OPUS session length",
        "OPUS-RS",
        "OPUS static",
        "RINEX file name",
    ],
    keywords: &[
        "OPUS",
        "NGS",
        "static",
        "rapid static",
        "RINEX",
        "session",
        "CORS",
        "day of year",
    ],
    inputs: &[
        Field::new(
            "session",
            "Session length",
            "Like 60 min",
            Kind::Quantity {
                q: QT::Time,
                unit: "min",
            },
        )
        .required()
        .core(),
        Field::new(
            "date",
            "Date (UTC)",
            "When the session starts, like 2026-09-22",
            Kind::Text { max_len: 10 },
        )
        .core(),
        Field::new(
            "station",
            "Station name",
            "Four characters, like base",
            Kind::Text { max_len: 4 },
        )
        .core(),
        Field::new(
            "start_hour",
            "Start hour",
            "Whole hour from 0 to 23, like 16",
            Kind::Number {
                min: 0.0,
                max: 23.0,
            },
        )
        .precision(Precision::Decimals(0))
        .core(),
    ],
    outputs: &[
        Field::new(
            "processing",
            "OPUS processing",
            "rapid static or static, by length",
            Kind::Text { max_len: 80 },
        ),
        Field::new(
            "software",
            "NGS software",
            "RSGPS for rapid static, PAGES for static",
            Kind::Text { max_len: 40 },
        ),
        Field::new(
            "requirements",
            "Data requirements",
            "From NGS, dated",
            Kind::Text { max_len: 400 },
        ),
        Field::new(
            "rinex",
            "RINEX 2 file name",
            "ssssdddh.yyo, where h is the UTC start-hour letter or 0 for 24 hours",
            Kind::Text { max_len: 12 },
        )
        .optional(),
        Field::new(
            "day_of_year",
            "Day of year",
            "UTC",
            Kind::Number {
                min: 1.0,
                max: 366.0,
            },
        )
        .precision(Precision::Decimals(0))
        .optional(),
    ],
    errors: &[ErrorCode::InvalidInput, ErrorCode::OutOfDomain],
    warnings: &[],
    model: "OPUS accepts 15 minutes to 48 hours of data; files under 2 hours go to RSGPS rapid-static processing and files from 2 to 48 hours go to PAGES static processing (NGS OPUS page, last modified 2026-09-09). The RINEX 2 short name is the 4-character station, day of year, UTC start-hour letter (a = 00 through x = 23, or 0 for a 24-hour data set), two-digit year, and o for observations",
    accuracy: "NGS guidance as of the date shown; check the OPUS page before a job. Rapid-static processing needs continuous data and good geometry and may not work in remote areas",
    when_to_use: "Use this when you are planning a static GNSS session to send to NGS OPUS. Enter the session length. To build the RINEX 2 short name, also enter the UTC start date, four-character station name, and UTC start hour. The tool tells you whether OPUS will run the file as rapid static or static, which NGS software handles it, and the data rules NGS lists.",
    limitations: "The rules come from the NGS OPUS page as of the date shown, and NGS can change them, so check that page before a job. The tool checks length only. It cannot tell whether your data is continuous, has enough satellites, or will solve, and rapid static may fail in remote areas. File names use the RINEX 2 short form, not the longer RINEX 3 form.",
    references: &[NGS_OPUS, NGS_RINEX],
    examples: &[Example {
        id: "primary",
        title: "The NGS RINEX naming example in a 60-minute session",
        input: r#"{"session":"60 min","date":"2023-01-09","station":"g287","start_hour":16}"#,
        source: "NOAA NGS OPUS Projects User Guide v2.0, section 5.1: the published file-name example is g287009q.23o",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.gnss.antenna-height",
            reason: "next",
        },
        Related {
            id: "survey.gnss.rtk-budget",
            reason: "alternative",
        },
        Related {
            id: "survey.gnss.dop",
            reason: "next",
        },
    ],
    sentence: "OPUS runs a session this long as {processing}.",
    limits: &[("batchRows", 10_000)],
    run: run_opus,
    ..ToolDef::BLANK
};

fn run_opus(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let minutes = ctx.req_quantity("session")?.to(unit(QT::Time, "min"));
    let processing = if !(15.0..=2880.0).contains(&minutes) {
        return Err(ToolError::new(
            ErrorCode::OutOfDomain,
            "OPUS takes sessions of 15 minutes to 48 hours; split or extend the session.",
        )
        .at("/session"));
    } else if minutes < 120.0 {
        "rapid static"
    } else {
        "static"
    };
    let software = if minutes < 120.0 {
        "RSGPS rapid-static software"
    } else {
        "PAGES static software"
    };
    let mut out = vec![
        ("processing", Json::str(processing)),
        ("software", Json::str(software)),
        (
            "requirements",
            Json::str(
                "Dual-frequency GPS (L1/L2) carrier phase recorded at 1, 2, 3, 5, 10, 15, or 30 s, crossing UTC midnight at most once; files under 2 hours need P2 and P1 or C1 observables. NGS OPUS page, last modified 2026-09-09.",
            ),
        ),
    ];
    let date = ctx.text("date")?;
    let station = ctx.text("station")?;
    let start_hour = ctx.number("start_hour")?;
    if date.is_none() {
        if station.is_some() {
            return Err(ToolError::invalid(
                "/station",
                "Enter the UTC start date when you enter a station name.",
            ));
        }
        if start_hour.is_some() {
            return Err(ToolError::invalid(
                "/start_hour",
                "Enter the UTC start date when you enter a start hour.",
            ));
        }
    }
    if let Some(d) = date {
        let (doy, yy) = day_of_year(&d).ok_or_else(|| {
            ToolError::invalid(
                "/date",
                format!("\"{d}\" is not a date like 2026-09-22 between 1980 and 2079."),
            )
        })?;
        let station = station.unwrap_or_else(|| "site".into());
        let st = station.trim().to_ascii_lowercase();
        if st.len() != 4 || !st.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(ToolError::invalid(
                "/station",
                "A RINEX 2 station name is four letters or digits, like base.",
            ));
        }
        let session_code = if minutes == 1440.0 {
            '0'
        } else {
            let hour = start_hour.ok_or_else(|| {
                ToolError::invalid(
                    "/start_hour",
                    "Enter the whole UTC hour from 0 to 23 to name a partial-day RINEX file.",
                )
            })?;
            if hour.fract() != 0.0 || !(0.0..=23.0).contains(&hour) {
                return Err(ToolError::invalid(
                    "/start_hour",
                    "The start hour must be a whole UTC hour from 0 to 23.",
                ));
            }
            char::from(b'a' + hour as u8)
        };
        out.push((
            "rinex",
            Json::str(format!("{st}{doy:03}{session_code}.{yy:02}o")),
        ));
        out.push(("day_of_year", Json::Num(f64::from(doy))));
    }
    if ctx.explaining() {
        let fmt = ctx.options.format;
        ctx.step(
            "Session length",
            "15 minutes to 48 hours",
            display::quantity(minutes, "min", Precision::Decimals(0), fmt),
            "accepted",
        );
        ctx.step(
            "Processing",
            "under 2 hours: rapid-static; 2 hours or more: static",
            display::quantity(minutes, "min", Precision::Decimals(0), fmt),
            processing,
        );
    }
    Ok(Json::obj(out))
}

// ---------------------------------------------------------------- antenna height

pub static ANTENNA_HEIGHT: ToolDef = ToolDef {
    id: "survey.gnss.antenna-height",
    version: "1.1.0",
    stability: gp_base::tool::Stability::Stable,
    title: "Antenna height from a slant measurement",
    summary: "The vertical height to the antenna reference point from a slant height measured to the edge of the antenna, its radius, and the signed measurement-point-to-ARP offset.",
    aliases: &[
        "slant height to vertical",
        "antenna ARP height",
        "GNSS antenna height",
    ],
    keywords: &[
        "antenna",
        "slant height",
        "ARP",
        "vertical height",
        "GNSS",
        "tripod",
        "HI",
    ],
    inputs: &[
        Field::new(
            "slant",
            "Slant height",
            "From the mark to the antenna's measurement point, like 1.800 m",
            Kind::Quantity {
                q: QT::Length,
                unit: "m",
            },
        )
        .required()
        .core(),
        Field::new(
            "radius",
            "Antenna radius",
            "Center to the measurement point, from ANTINFO or the manual, like 0.100 m",
            Kind::Quantity {
                q: QT::Length,
                unit: "m",
            },
        )
        .required()
        .core(),
        Field::new(
            "offset",
            "Measurement point to ARP",
            "Vertical, up positive, like 0.000 m (the default)",
            Kind::Quantity {
                q: QT::Length,
                unit: "m",
            },
        )
        .core(),
    ],
    outputs: &[
        Field::new(
            "vertical",
            "Vertical height to the ARP",
            "√(slant² − radius²) + offset",
            Kind::Quantity {
                q: QT::Length,
                unit: "m",
            },
        )
        .precision(Precision::Decimals(4)),
        Field::new(
            "difference",
            "Slant minus vertical",
            "Positive when using the slant as-is would add height",
            Kind::Quantity {
                q: QT::Length,
                unit: "m",
            },
        )
        .precision(Precision::Decimals(4)),
    ],
    errors: &[ErrorCode::InvalidInput],
    warnings: &["UNIT_ASSUMED"],
    model: "The slant, the radius, and the vertical make a right triangle: vertical to the measurement point = √(slant² − radius²), plus the vertical offset from that point to the ARP",
    accuracy: "Exact geometry; as good as the tape and the antenna's published radius and offset",
    when_to_use: "Use this when you measure a GNSS antenna height with a tape on a slant, from the mark to the edge of the antenna, and need the vertical height. Enter the slant, the antenna radius from NGS ANTINFO or the maker's manual, and the offset from that edge point to the antenna reference point. It returns the vertical height to the ARP and the signed difference from the raw slant.",
    limitations: "The math is one right triangle, so it assumes the pole or tripod is set over the mark and that the radius and offset match your exact antenna model. A wrong model, a slant taken to a different notch, or a bad tape read carries straight into every height. Phase center corrections are not added here; your processing software applies those later, starting from the ARP.",
    references: &[NGS_ANTENNA, IGAGE_I9],
    examples: &[Example {
        id: "primary",
        title: "iG9 slant measurement to its antenna reference point",
        input: r#"{"slant":"2.123 m","radius":"0.07505 m","offset":"-0.0742 m"}"#,
        source: "iGage iG9 User Manual, revision L (2021), page 83: 2.123 m slant gives 2.0474 m vertical",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.gnss.opus-plan",
            reason: "next",
        },
        Related {
            id: "survey.reduction.combined-factor",
            reason: "next",
        },
        Related {
            id: "survey.gnss.localization",
            reason: "next",
        },
    ],
    sentence: "The antenna reference point is {vertical} above the mark.",
    limits: &[("batchRows", 10_000)],
    run: run_antenna,
    ..ToolDef::BLANK
};

fn run_antenna(ctx: &mut Ctx) -> Result<Json, ToolError> {
    let m = unit(QT::Length, "m");
    let s = ctx.req_quantity("slant")?.to(m);
    let r = ctx.req_quantity("radius")?.to(m);
    let off = ctx.quantity("offset")?.map_or(0.0, |q| q.to(m));
    if !s.is_finite() || s <= 0.0 || s > 100.0 {
        return Err(ToolError::invalid(
            "/slant",
            "The slant height must be over 0 and no more than 100 m.",
        ));
    }
    if !r.is_finite() || r < 0.0 {
        return Err(ToolError::invalid(
            "/radius",
            "The antenna radius must be 0 or more.",
        ));
    }
    if s <= r {
        return Err(ToolError::invalid(
            "/slant",
            "The slant height must be longer than the antenna radius.",
        ));
    }
    if !off.is_finite() || off.abs() > 1.0 {
        return Err(ToolError::invalid(
            "/offset",
            "The measurement-point offset must be within ±1 m.",
        ));
    }
    let v = sqrt(s * s - r * r) + off;
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |x: f64, dp: u8| display::number(x, Precision::Decimals(dp), fmt);
        ctx.step(
            "Vertical to the measurement point",
            "√(slant² − radius²)",
            format!("√({}² − {}²)", n(s, 4), n(r, 4)),
            format!("{} m", n(v - off, 4)),
        );
        ctx.step(
            "Vertical to the ARP",
            "+ offset",
            format!("{} + {}", n(v - off, 4), n(off, 4)),
            display::quantity(v, "m", Precision::Decimals(4), fmt),
        );
    }
    let q = |x: f64| Q { value: x, unit: m };
    Ok(Json::obj(vec![
        ("vertical", ctx.out("vertical", q(v))),
        ("difference", ctx.out("difference", q(s - v))),
    ]))
}

// ---------------------------------------------------------------- ALTA/NSPS relative positional precision

const ALTA_2026: Reference = Reference {
    title: "Minimum Standard Detail Requirements for ALTA/NSPS Land Title Surveys",
    issuer: "American Land Title Association and National Society of Professional Surveyors",
    year: 2026,
    edition: "2026 standards, effective February 23, 2026",
    locator: "Section 3.E.i (Relative Positional Precision: the semi-major axis of the 95% error ellipse between adjacent corners) and 3.E.v (at most 2 cm (0.07 feet) plus 50 ppm)",
    url: "https://cdn.ymaws.com/nsps.us.com/resource/resmgr/alta_standards/2026_OFFICIAL_FINAL_PDF_ALTA.pdf",
};

/// The two-dimensional 95% factor, √(χ²₂,0.95) = √5.991.
const K95: f64 = 2.447_746_830_680_816;

pub static ALTA_RPP: ToolDef = ToolDef {
    id: "survey.land.alta-rpp",
    version: "1.0.1",
    stability: gp_base::tool::Stability::Stable,
    title: "ALTA/NSPS relative positional precision",
    summary: "The allowable relative positional precision between two adjacent boundary corners under the 2026 ALTA/NSPS standards, compared with the 95% error ellipse from your adjustment.",
    aliases: &[
        "ALTA RPP",
        "relative positional precision",
        "ALTA survey precision check",
        "RPP calculator",
    ],
    keywords: &[
        "ALTA",
        "NSPS",
        "RPP",
        "relative positional precision",
        "error ellipse",
        "land title survey",
        "50 ppm",
    ],
    inputs: &[
        Field::new(
            "distance",
            "Distance between the corners",
            "Direct, like 1000 ft",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .required()
        .core(),
        Field::new(
            "semi_major",
            "95% ellipse semi-major axis",
            "Of the line between the corners, from the adjustment, like 0.05 ft",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .core(),
        Field::new(
            "sigma_e",
            "σ of the east difference",
            "Or give the covariance, like 0.02 ft",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .core(),
        Field::new(
            "sigma_n",
            "σ of the north difference",
            "Like 0.015 ft",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .core(),
        Field::new(
            "covariance",
            "East-north covariance",
            "In square feet, like 0.0001 (the default 0)",
            Kind::Number {
                min: -1e6,
                max: 1e6,
            },
        ),
        Field::new(
            "misclosure",
            "Traverse misclosure",
            "Like 0.05 ft. Not a measure of RPP; the tool explains why",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        ),
    ],
    outputs: &[
        Field::new(
            "allowable",
            "Allowable RPP",
            "2 cm (0.07 ft) + 50 ppm of the distance",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .precision(Precision::Decimals(3)),
        Field::new(
            "semi_major_95",
            "Your 95% semi-major axis",
            "Given, or 2.4477 × the largest σ of the covariance",
            Kind::Quantity {
                q: QT::Length,
                unit: "ft",
            },
        )
        .precision(Precision::Decimals(3))
        .optional(),
        Field::new(
            "status",
            "Against the standard",
            "Within, near, or beyond the allowable RPP",
            Kind::Text { max_len: 120 },
        )
        .status("threshold", "alta-nsps")
        .optional(),
    ],
    errors: &[ErrorCode::InvalidInput],
    warnings: &["UNIT_ASSUMED"],
    model: "Allowable = 2 cm (0.07 ft when the distance is in feet) + 50 × 10⁻⁶ × distance (ALTA/NSPS 2026, 3.E.v). RPP is the semi-major axis of the 95% error ellipse of the line between the corners: 2.448 × √(largest eigenvalue of the east-north covariance) when a covariance is given",
    accuracy: "The allowable value is exact; the comparison is as good as the adjustment's weighting. Misclosure is not RPP and is refused",
    when_to_use: "Use this when you are checking an ALTA/NSPS land title survey against the 2026 standards. Enter the distance between two adjacent boundary corners and either the 95% ellipse semi-major axis from your least-squares adjustment or the standard errors and covariance. It returns the allowable relative positional precision, 2 cm plus 50 ppm, and says whether your result is within, near, or beyond it.",
    limitations: "It checks one pair of corners at a time. The result is only as good as the adjustment behind it, including the weights you gave each measurement. A traverse misclosure is not relative positional precision, and the tool will not treat it as one. The standard's own text, the client's contract, and the surveyor in charge decide whether the survey complies.",
    references: &[ALTA_2026],
    examples: &[Example {
        id: "primary",
        title: "Adjacent corners 1,000 ft apart, a 0.05 ft ellipse",
        input: r#"{"distance":"1000 ft","semi_major":"0.05 ft"}"#,
        source: "add-practitioner-essentials RPP scenario: 0.12 ft allowable at 1,000 ft",
    }],
    primary_example: "primary",
    visualization: &[Layer {
        kind: "table-only",
        map: &[],
    }],
    related: &[
        Related {
            id: "survey.cogo.traverse-closure",
            reason: "alternative",
        },
        Related {
            id: "survey.cogo.least-squares-2d",
            reason: "alternative",
        },
        Related {
            id: "survey.cogo.inverse",
            reason: "next",
        },
    ],
    sentence: "The standard allows {allowable} between these corners.",
    limits: &[("batchRows", 10_000)],
    run: run_alta,
    ..ToolDef::BLANK
};

fn run_alta(ctx: &mut Ctx) -> Result<Json, ToolError> {
    if ctx.is_set("misclosure") {
        return Err(ToolError::invalid(
            "/misclosure",
            "Relative positional precision is judged from the 95% relative error ellipse between adjacent corners, not from a traverse misclosure. Give the ellipse's semi-major axis, or the covariance of the corners' coordinate difference, from your least-squares adjustment.",
        ));
    }
    let dq = ctx.req_quantity("distance")?;
    let (ft, m) = (unit(QT::Length, "ft"), unit(QT::Length, "m"));
    let metric = crate::is_metric(dq.unit);
    let d = dq.base();
    if d.is_nan() || !(0.0..=100_000.0).contains(&d) {
        return Err(ToolError::invalid(
            "/distance",
            "Give a distance between the corners from 0 to 100 km.",
        ));
    }
    // The foot the distance was given in: US survey (1200/3937 m) or international.
    let survey_ft = dq.unit.symbol == "ftUS";
    let foot = if survey_ft { 1200.0 / 3937.0 } else { 0.3048 };
    let constant = if metric { 0.02 } else { 0.07 * foot };
    let allowable = constant + 50e-6 * d;
    let ellipse = match (
        ctx.quantity("semi_major")?,
        ctx.quantity("sigma_e")?,
        ctx.quantity("sigma_n")?,
    ) {
        (Some(a), None, None) => Some(a.base()),
        (None, Some(se), Some(sn)) => {
            let (se, sn) = (se.base(), sn.base());
            // Covariance is entered in the distance's unit squared.
            let scale = if metric { 1.0 } else { foot * foot };
            let c = ctx.number("covariance")?.unwrap_or(0.0) * scale;
            let (a, b) = (se * se, sn * sn);
            let big = (a + b) / 2.0 + sqrt(((a - b) / 2.0).powi(2) + c * c);
            if c * c > a * b {
                return Err(ToolError::invalid(
                    "/covariance",
                    "That covariance is larger than the two variances allow.",
                ));
            }
            Some(K95 * sqrt(big))
        }
        (None, None, None) => None,
        _ => {
            return Err(ToolError::invalid(
                "/semi_major",
                "Give the ellipse's semi-major axis, or both σ values (and the covariance), not a mix.",
            ));
        }
    };
    let u = if metric {
        m
    } else if survey_ft {
        dq.unit
    } else {
        ft
    };
    let q = |v: f64| Q { value: v, unit: m };
    // Meters to the distance's own unit, for the text.
    let conv = |v: f64| Q { value: v, unit: m }.to(u);
    let mut out = vec![("allowable", ctx.out("allowable", q(allowable)))];
    if let Some(e) = ellipse {
        if e.is_nan() || e < 0.0 {
            return Err(ToolError::invalid(
                "/semi_major",
                "The ellipse must be zero or larger.",
            ));
        }
        out.push(("semi_major_95", ctx.out("semi_major_95", q(e))));
        let label = format!(
            "{} allowable RPP (ALTA/NSPS 2026)",
            display::quantity(
                conv(allowable),
                u.symbol,
                Precision::Decimals(3),
                ctx.options.format
            )
        );
        out.push((
            "status",
            Json::str(gp_base::status::threshold(
                e,
                allowable,
                gp_base::status::NEAR_MARGIN,
                &label,
            )),
        ));
    }
    if ctx.explaining() {
        let fmt = ctx.options.format;
        let n = move |x: f64, dp: u8| display::number(x, Precision::Decimals(dp), fmt);
        ctx.step(
            "Distance term",
            "50 × 10⁻⁶ × distance",
            format!("50 × 10⁻⁶ × {}", n(conv(d), 3)),
            format!("{} {}", n(conv(50e-6 * d), 3), u.symbol),
        );
        ctx.step(
            "Allowable RPP",
            if metric {
                "2 cm + distance term"
            } else if survey_ft {
                "0.07 ftUS + distance term"
            } else {
                "0.07 ft + distance term"
            },
            format!("{} + {}", n(conv(constant), 3), n(conv(50e-6 * d), 3)),
            display::quantity(conv(allowable), u.symbol, Precision::Decimals(3), fmt),
        );
    }
    Ok(Json::obj(out))
}
