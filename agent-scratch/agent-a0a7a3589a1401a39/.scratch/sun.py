exec(open('.scratch/fixed.py').read().split("sub('core")[0])
p = 'core/crates/gp-base/src/tool.rs'
sub(p, '''    /// Declared limits, as (name, value).
    pub limits: &'static [(&'static str, u64)],''', '''    /// Declared limits, as (name, value).
    pub limits: &'static [(&'static str, u64)],
    /// Plain words for coded text outputs, as (code, words): the result keeps
    /// the code for machines, and `display` and the sentence show the words.
    pub words: &'static [(&'static str, &'static str)],''')
sub(p, '''        limits: &[],''', '''        limits: &[],
        words: &[],''')
sub(p, '''            (Kind::Text { .. }, Some(Json::Str(t))) => Some(Val::text(t.clone())),
            _ => None,
        };
        if let Some(v) = val {
            values.push((f.name, v));
        }
    }''', '''            (Kind::Text { .. }, Some(Json::Str(t))) => Some(Val::text(
                def.words
                    .iter()
                    .find(|(code, _)| code == t)
                    .map_or_else(|| t.clone(), |(_, w)| (*w).to_owned()),
            )),
            _ => None,
        };
        if let Some(v) = val {
            values.push((f.name, v));
        }
    }''')

p = 'core/crates/gp-time/src/solar.rs'
sub(p, '''    sentence: "Sunrise is {sunrise} and sunset is {sunset}.",
    limits: &[("batchRows", 1_000)],
    run: run_events,''', '''    sentence: "{if day_minutes >= 1440}The sun stays up all day, so there is no sunrise or sunset.{else}{if day_minutes <= 0}The sun stays down all day, so there is no sunrise or sunset.{else}Sunrise is {sunrise} and sunset is {sunset}.{/if}{/if}",
    limits: &[("batchRows", 1_000)],
    words: EVENT_WORDS,
    run: run_events,''')
sub(p, '''pub static EVENTS: ToolDef = ToolDef {''', '''/// What a reader sees for each documented polar-state code.
const EVENT_WORDS: &[(&str, &str)] = &[
    ("polar-day", "Polar day: the sun stays up all day"),
    ("polar-night", "Polar night: the sun stays down all day"),
    (
        "no-civil-twilight-begin",
        "None: the sun does not get low enough for civil twilight to begin",
    ),
    (
        "no-civil-twilight-end",
        "None: the sun does not get low enough for civil twilight to end",
    ),
    (
        "no-civil-twilight",
        "None: the sun does not get high enough for civil twilight",
    ),
    (
        "no-nautical-twilight-begin",
        "None: the sun does not get low enough for nautical twilight to begin",
    ),
    (
        "no-nautical-twilight-end",
        "None: the sun does not get low enough for nautical twilight to end",
    ),
    (
        "no-nautical-twilight",
        "None: the sun does not get high enough for nautical twilight",
    ),
    (
        "no-astronomical-twilight-begin",
        "None: the sun does not get low enough for astronomical twilight to begin",
    ),
    (
        "no-astronomical-twilight-end",
        "None: the sun does not get low enough for astronomical twilight to end",
    ),
    (
        "no-astronomical-twilight",
        "None: the sun does not get high enough for astronomical twilight",
    ),
    ("normal", "Normal: the sun rises and sets"),
];

pub static EVENTS: ToolDef = ToolDef {''')
sub(p, '''    out.push(("day_minutes", Json::Num(minutes.round())));
    Ok(Json::obj(out))''', '''    // A day with a sunrise and a sunset keeps 1 to 1,439 minutes, so 0 and
    // 1,440 always mean polar night and polar day.
    let minutes = match state {
        "normal" => minutes.round().clamp(1.0, 1439.0),
        _ => minutes,
    };
    out.push(("day_minutes", Json::Num(minutes)));
    Ok(Json::obj(out))''')
