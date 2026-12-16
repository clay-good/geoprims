exec(open('.scratch/fixed.py').read().split("sub('core")[0])
p='core/crates/gp-aviation/src/weather.rs'
sub(p, '''            "A or Q group",
            QT::Pressure,
            "inHg",
        )
        .precision(Precision::Decimals(2))''', '''            "A or Q group",
            QT::Pressure,
            "inHg",
        )
        .precision(Precision::Fixed(2))''')
sub(p, '''                        "altimeter {} inHg",
                        display::number(x, Precision::Decimals(2), fmt)''', '''                        "altimeter {} inHg",
                        display::number(x, Precision::Fixed(2), fmt)''')
p='core/crates/gp-aviation/src/qcodes.rs'
sub(p, '''            "Set it and the altimeter reads field elevation on the ground",
            QT::Pressure,
            "inHg",
        )
        .precision(Precision::Decimals(2))''', '''            "Set it and the altimeter reads field elevation on the ground",
            QT::Pressure,
            "inHg",
        )
        .precision(Precision::Fixed(2))''')
sub(p, '''            "From QFE, as US weather stations compute it",
            QT::Pressure,
            "inHg",
        )
        .precision(Precision::Decimals(2))''', '''            "From QFE, as US weather stations compute it",
            QT::Pressure,
            "inHg",
        )
        .precision(Precision::Fixed(2))''')
p='core/crates/gp-aviation/src/lib.rs'
sub(p, '''            format!("p from QNH {} inHg at {} ft", n(inhg, 2), n(elev.to(ft), 0)),''', '''            format!(
                "p from QNH {} inHg at {} ft",
                display::number(inhg, Precision::Fixed(2), fmt),
                n(elev.to(ft), 0)
            ),''')
