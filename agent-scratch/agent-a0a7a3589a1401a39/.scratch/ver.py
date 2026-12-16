exec(open('.scratch/fixed.py').read().split("sub('core")[0])
A = 'core/crates/gp-aviation/src/'
T = 'core/crates/gp-time/src/'
sub(A + 'lib.rs', '''    id: "aviation.wind.runway-components",
    diagram_inline: true,''', '''    id: "aviation.wind.runway-components",
    version: "1.0.1",
    diagram_inline: true,''')
sub(A + 'lib.rs', '''    id: "aviation.wind.heading-groundspeed",
    diagram_inline: true,''', '''    id: "aviation.wind.heading-groundspeed",
    version: "1.0.1",
    diagram_inline: true,''')
sub(A + 'qcodes.rs', '''    id: "aviation.altimetry.q-codes",
    version: "1.1.0",''', '''    id: "aviation.altimetry.q-codes",
    version: "1.1.1",''')
sub(A + 'weather.rs', '''    id: "aviation.weather.metar-decode",
    stability: gp_base::tool::Stability::Stable,
    version: "1.1.0",''', '''    id: "aviation.weather.metar-decode",
    stability: gp_base::tool::Stability::Stable,
    version: "1.1.1",''')
sub(A + 'weather.rs', '''    id: "aviation.weather.fb-winds-decode",
    stability: gp_base::tool::Stability::Stable,''', '''    id: "aviation.weather.fb-winds-decode",
    stability: gp_base::tool::Stability::Stable,
    version: "1.1.0",''')
sub(T + 'lib.rs', '''    id: "time.scale.utc-offset",
    stability: gp_base::tool::Stability::Stable,''', '''    id: "time.scale.utc-offset",
    stability: gp_base::tool::Stability::Stable,
    version: "1.1.0",''')
sub(T + 'solar.rs', '''    id: "time.sun.events",
    stability: gp_base::tool::Stability::Stable,''', '''    id: "time.sun.events",
    stability: gp_base::tool::Stability::Stable,
    version: "1.0.1",''')
