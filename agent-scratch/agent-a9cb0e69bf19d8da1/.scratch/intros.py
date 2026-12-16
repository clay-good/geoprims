import json, re

p = 'data/hubs.json'
s = open(p).read()

intros = {
    'aviation': "Aviation calculators for pilots planning a flight: altimetry, the standard atmosphere, airspeed, wind, weight and balance, fuel, performance, IFR holding and DME geometry, and plain-language weather decoding. Each tool shows its method and sources under \"How we got this,\" with the common rule of thumb beside the exact answer. A good place to start is the METAR decoder, then density altitude and runway wind components for the departure. These are planning and education aids: your POH or AFM, current charts, and ATC govern.",
    'aviation.airspace': "Draws the area a TFR or NOTAM describes, from a circle around a point or fix to a list of corner points, with its altitude limits, and lets you download it as GeoJSON. Pilots and drone operators use it to see where a restriction sits before a flight. Start with the TFR and NOTAM area tool and paste the coordinates as the NOTAM gives them. It draws only what you enter, so check the drawing against the official NOTAM text before you rely on it.",
    'aviation.airspeed': "Turns the number on the airspeed indicator into calibrated airspeed, true airspeed, and Mach, and works back from a true airspeed or Mach to the calibrated airspeed to fly. Pilots use it for flight planning, the wind triangle, and checking cruise performance. Start with the true airspeed tool, which shows the 2% per 1,000 ft rule beside the exact answer. Correct indicated airspeed to calibrated first, from the calibration table in your POH or AFM, because the rest of the chain assumes calibrated airspeed.",
    'aviation.altimetry': "Pressure altitude, the standard temperature for it, density altitude, flight levels, the QNH, QFE, and QNE settings, and cold-temperature corrections. Pilots use these tools before a hot or high departure, when planning a flight level, and when flying approaches on a cold day. Start with pressure altitude, then carry it into density altitude. Remember that the altimeter reads correctly only in standard temperatures: in cold air you are lower than it shows, which the cold temperature tool corrects for.",
    'aviation.atmosphere': "The ICAO standard atmosphere at any altitude, humidity and dew point relations, and estimates of cloud base and freezing level. Pilots use it to see how far today's air is from standard and to judge where cumulus clouds will form. Start with the standard atmosphere tool for pressure, temperature, and density at a height. The standard atmosphere is a reference model, not a forecast, and the cloud base from the temperature and dew point spread is an estimate for well-mixed air, not a report.",
    'aviation.ifr': "Holding entries, holding speeds and wind correction, DME slant range and arcs, radial fixes and intercepts, and time to a station, for instrument pilots planning or reviewing a procedure. Start with the holding entry tool, which picks direct, teardrop, or parallel from your heading and the hold's inbound course, per AIM 5-3-8. Decide the entry from your heading as you reach the fix, not from where you are when the clearance comes. ATC instructions and the published procedure always govern.",
    'aviation.loading': "Weight and balance, fuel weight, fuel planning with the legal reserve, weight shifts, ballast, and reading a POH performance table between its printed values. Pilots use these tools before every flight where weight or fuel is close. Start with weight and balance, which checks your center of gravity against your envelope at takeoff and after the fuel burn. Check both: burning fuel moves the CG, and a load that is in limits for takeoff can be out of limits for landing.",
    'aviation.performance': "Climb gradient and vertical speed, top of descent, the visual descent point, glide range with wind, turn radius and load factor, pivotal altitude, and range per gallon. Pilots use these tools for departure climb requirements, descent planning, and emergency glide planning. Start with top of descent, which shows the 3-to-1 and 5 times groundspeed rules beside the exact values. Both rules start you down a little late and descend a little slowly, so on a long descent they leave you high.",
    'aviation.weather': "Decoders for METARs, TAFs, and FB winds and temperatures aloft, turning the coded text into plain language with each group explained. Pilots use them during preflight briefings and to check a report they are not sure how to read. Start with the METAR decoder, then carry its wind, temperature, and altimeter setting into the wind and altimetry tools. Remember that winds in METARs, TAFs, and forecasts aloft are from true north, while ATIS and tower winds are magnetic.",
    'aviation.wind': "The wind triangle in every direction, runway headwind and crosswind components, ranking runways for a wind, winds aloft between forecast levels, true course to compass heading, and the 1-in-60 rule for getting back on course. Pilots use these tools for cross-country planning and runway choice. Start with heading and groundspeed, the wind side of the E6B solved exactly. Work in one reference: forecast winds are true, runways and ATIS winds are magnetic, so convert before you compare.",
}

def words(t):
    return len(t.split())

for k, v in intros.items():
    n = words(v)
    sentences = len(re.findall(r'[.!?](?:\s|$)', v))
    print(k, n, sentences)
    assert 60 <= n <= 120, (k, n)

# Insert one line per field: after the summary line of each aviation group hub; the domain entry before aviation.airspace.
for k, v in intros.items():
    line = json.dumps(v, ensure_ascii=False)
    if k == 'aviation':
        anchor = '    "aviation.airspace": {\n'
        assert s.count(anchor) == 1
        s = s.replace(anchor, '    "aviation": {\n      "intro": ' + line + '\n    },\n' + anchor)
    else:
        m = re.search(r'    "' + re.escape(k) + r'": \{\n      "summary": .*\n', s)
        assert m, k
        s = s[:m.end()] + '      "intro": ' + line + ',\n' + s[m.end():]

d = json.loads(s)['hubs']
for k, v in intros.items():
    assert d[k]['intro'] == v
open(p, 'w').write(s)
