exec(open('.scratch/fixed.py').read().split("sub('core")[0])
p = 'core/crates/gp-time/src/lib.rs'
sub(p, '''    outputs: &[
        text("zulu", "Zulu", "HHMMZ"),
        text("utc", "UTC", "ISO 8601 UTC time"),''', '''    outputs: &[
        text(
            "answer",
            "Answer",
            "The converted time: HHMMZ for local-to-utc, local clock time and zone for utc-to-local",
        ),
        Field::new(
            "to_local",
            "Converted to local",
            "1 when the answer is local time (utc-to-local), 0 when it is UTC",
            Kind::Number { min: 0.0, max: 1.0 },
        )
        .precision(Precision::Decimals(0)),
        text("zulu", "Zulu", "HHMMZ"),
        text("utc", "UTC", "ISO 8601 UTC time"),''')
sub(p, '''            "When UTC and local dates differ",
        )
        .optional(),''', '''            "When UTC and local dates differ",
        )
        .optional(),
        text(
            "local_date_change",
            "Local date change",
            "For utc-to-local, the local date when it differs from the UTC date",
        )
        .optional(),''')
sub(p, '''    sentence: "That is {zulu}.{if day_shift != 0} The UTC date is {date_change}.{/if}",''',
'''    sentence: "That is {answer}.{if day_shift != 0}{if to_local == 1} The local date is {local_date_change}.{else} The UTC date is {date_change}.{/if}{/if}",''')
sub(p, '''    let mut out = vec![
        (
            "zulu",
            Json::str(format!(
                "{:02}{:02}Z",
                (us as i64) / 3600,
                (us as i64) / 60 % 60
            )),
        ),''', '''    let zulu = format!("{:02}{:02}Z", (us as i64) / 3600, (us as i64) / 60 % 60);
    let abbr = zone.abbr_at(unix);
    let answer = if to_utc_dir {
        zulu.clone()
    } else {
        let clock = format!("{:02}:{:02}", (ls as i64) / 3600, (ls as i64) / 60 % 60);
        match &abbr {
            // Numeric tzdb abbreviations (like -03) read better as an offset.
            Some(a) if !a.starts_with(['+', '-']) => format!("{clock} {a}"),
            _ => format!("{clock} (UTC{})", civil::offset_text(off, false)),
        }
    };
    let mut out = vec![
        ("answer", Json::str(answer)),
        ("to_local", Json::Num(if to_utc_dir { 0.0 } else { 1.0 })),
        ("zulu", Json::str(zulu)),''')
sub(p, '''    if let Some(a) = zone.abbr_at(unix) {
        out.push(("abbr", Json::str(a)));
    }
    if ud != ld {''', '''    if let Some(a) = abbr {
        out.push(("abbr", Json::str(a)));
    }
    if ud != ld {''')
sub(p, '''            Json::str(format!("{} ({which})", civil::date(ud))),
        ));
    }''', '''            Json::str(format!("{} ({which})", civil::date(ud))),
        ));
        if !to_utc_dir {
            let which = if ld > ud {
                "the next day"
            } else {
                "the previous day"
            };
            out.push((
                "local_date_change",
                Json::str(format!("{} ({which})", civil::date(ld))),
            ));
        }
    }''')
