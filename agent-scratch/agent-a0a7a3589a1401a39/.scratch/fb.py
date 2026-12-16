exec(open('.scratch/fixed.py').read().split("sub('core")[0])
p = 'core/crates/gp-aviation/src/weather.rs'
sub(p, '''    .precision(Precision::Decimals(0))
    .optional(),
    text("text", "Decoded", "In plain words", 120),
];''', '''    .precision(Precision::Decimals(0))
    .optional(),
    text(
        "speed_bound",
        "Speed bound",
        "at-least when the group is coded 199 kt, which means 199 kt or greater; absent otherwise",
        8,
    )
    .optional(),
    text("text", "Decoded", "In plain words", 120),
];''')
sub(p, '''    warnings: &["EXPERIMENTAL_TOOL"],
    model: "FB winds and temperatures aloft coding: direction in tens of degrees true, 51-86 means add 100 kt, 9900 is light and variable,''',
'''    warnings: &["SPEED_AT_LEAST", "EXPERIMENTAL_TOOL"],
    model: "FB winds and temperatures aloft coding: direction in tens of degrees true, 51-86 means add 100 kt, a coded 199 kt means 199 kt or greater, 9900 is light and variable,''')
sub(p, '''    sentence: "Decoded the winds aloft. Winds are true. Get a current official briefing before flight.",''',
'''    sentence: "Decoded the winds aloft. Winds are true.{warn SPEED_AT_LEAST} A speed of 199 kt means 199 kt or greater.{/warn} Get a current official briefing before flight.",''')
sub(p, '''        let wind = match d.dir {
            None => "light and variable (less than 5 kt)".to_owned(),
            Some(dir) => format!(
                "{:03}° true at {} kt",
                dir as i64,
                display::number(d.speed, Precision::Decimals(0), fmt)
            ),
        };''', '''        // FAA-H-8083-28B 27.2.1.1.1: 200 kt or more is coded as 199 kt.
        let at_least = d.dir.is_some() && d.speed >= FB_MAX_KT;
        let wind = match d.dir {
            None => "light and variable (less than 5 kt)".to_owned(),
            Some(dir) => format!(
                "{:03}° true at {} kt{}",
                dir as i64,
                display::number(d.speed, Precision::Decimals(0), fmt),
                if at_least { " or greater" } else { "" }
            ),
        };''')
sub(p, '''            ctx.emit("speed", q(d.speed, QT::Speed, "kt"), unit(QT::Speed, "kt")),
        ));
        if let Some(t) = d.temp {''', '''            ctx.emit("speed", q(d.speed, QT::Speed, "kt"), unit(QT::Speed, "kt")),
        ));
        if at_least {
            row.push(("speed_bound", Json::str("at-least")));
            if !ctx.warnings.iter().any(|w| w.code == "SPEED_AT_LEAST") {
                ctx.warnings.push(
                    Warning::new(
                        "SPEED_AT_LEAST",
                        "A wind coded as 199 kt means 199 kt or greater; FB forecasts code 200 kt and more as 199 kt.",
                    )
                    .at("/report"),
                );
            }
        }
        if let Some(t) = d.temp {''')
sub(p, '''/// A decoded FB group.''', '''/// The highest speed an FB group can code; it stands for this speed or greater.
pub const FB_MAX_KT: f64 = 199.0;

/// A decoded FB group.''')

p = 'data/codes.json'
sub(p, '''    "SUSPECT_SCALING": {''', '''    "SPEED_AT_LEAST": {
      "severity": "info",
      "message": "A speed is a lower bound: the coded value means that speed or greater."
    },
    "SUSPECT_SCALING": {''')
