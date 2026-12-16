def sub(p, old, new):
    s = open(p).read()
    assert s.count(old) == 1, (p, old[:60], s.count(old))
    open(p, 'w').write(s.replace(old, new))

sub('core/crates/gp-base/src/tool.rs', '''    /// Decimals without digit grouping, for identifiers (GPS week 2436, JD 2461301.5).
    Plain(u8),
}''', '''    /// Decimals without digit grouping, for identifiers (GPS week 2436, JD 2461301.5).
    Plain(u8),
    /// Decimals that keep their trailing zeros, for a value reported to a fixed
    /// resolution (an altimeter setting of 29.80 inHg). It applies in the
    /// field's declared unit; in any other unit it reads like `Decimals`.
    Fixed(u8),
}''')

sub('core/crates/gp-base/src/tool.rs', '''                    (Some(Json::Num(x)), Some(Json::Str(u)), Kind::Quantity { q, .. }) => {
                        Some(Val::num(*x, units::by_symbol(q, u), precision))
                    }''', '''                    (Some(Json::Num(x)), Some(Json::Str(u)), Kind::Quantity { q, unit }) => {
                        let precision = match precision {
                            Precision::Fixed(p) if u != unit => Precision::Decimals(p),
                            p => p,
                        };
                        Some(Val::num(*x, units::by_symbol(q, u), precision))
                    }''')

sub('core/crates/gp-base/src/manifest.rs', '''                    ("grouping", Json::Bool(false)),
                ]),
            },''', '''                    ("grouping", Json::Bool(false)),
                ]),
                Precision::Fixed(n) => Json::obj([
                    ("decimals", Json::Num(n.into())),
                    ("trailingZeros", Json::Bool(true)),
                ]),
            },''')

p = 'core/crates/gp-base/src/display.rs'
sub(p, '''pub fn number(x: f64, precision: Precision, format: NumberFormat) -> String {
    if !x.is_finite() {''', '''pub fn number(x: f64, precision: Precision, format: NumberFormat) -> String {
    if let Precision::Fixed(p) = precision {
        return pad_decimals(number(x, Precision::Decimals(p), format), p, format);
    }
    if !x.is_finite() {''')
sub(p, '''fn to_str(d: &[u8]) -> String {''', '''/// Pads a rounded number back out to `p` decimals (`Precision::Fixed`).
fn pad_decimals(s: String, p: u8, format: NumberFormat) -> String {
    if p == 0 || s == "—" {
        return s;
    }
    let point = match format {
        NumberFormat::DecimalPoint => '.',
        NumberFormat::DecimalComma => ',',
    };
    let have = s.find(point).map_or(0, |i| s.len() - i - 1);
    let mut s = s;
    if have == 0 {
        s.push(point);
    }
    s.push_str(&"0".repeat(usize::from(p) - have));
    s
}

fn to_str(d: &[u8]) -> String {''')
sub(p, '''            (-0.001, D(1), "0"),
        ];''', '''            (-0.001, D(1), "0"),
            (29.8, Precision::Fixed(2), "29.80"),
            (30.0, Precision::Fixed(2), "30.00"),
            (29.921, Precision::Fixed(2), "29.92"),
            (0.0, Precision::Fixed(2), "0.00"),
            (1013.0, Precision::Fixed(0), "1,013"),
        ];''')
sub(p, '''            "12\\u{202f}345,68"
        );''', '''            "12\\u{202f}345,68"
        );
        assert_eq!(
            number(29.8, Precision::Fixed(2), NumberFormat::DecimalComma),
            "29,80"
        );''')
