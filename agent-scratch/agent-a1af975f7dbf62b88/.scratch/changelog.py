import json

p = 'data/changelog.json'
d = json.load(open(p))
survey = ["survey.cogo.angular-closure", "survey.cogo.intersection", "survey.cogo.least-squares-2d", "survey.cogo.offset-shot", "survey.cogo.resection", "survey.cogo.station-offset", "survey.curves.curve-layout", "survey.curves.sight-distance", "survey.curves.spiral", "survey.curves.unequal-vertical-curve", "survey.earthwork.borrow-pit", "survey.earthwork.section-area", "survey.earthwork.slope-stake", "survey.earthwork.stockpile", "survey.gnss.localization", "survey.reduction.curvature-refraction", "survey.reduction.inaccessible-height", "survey.reduction.level-run", "survey.reduction.slope", "survey.reduction.stadia"]
new = [
    {
        "date": "2026-09-23",
        "kind": "result-change",
        "tools": ["drone.photogrammetry.trigger"],
        "vectors": ["drone.photogrammetry.trigger v010"],
        "summary": "The forest overlap preset (version 1.1.0) is now 85% front and 85% side. It used 85% front and 70% side, but Pix4D's page recommends at least 85% frontal and side overlap for forest and dense vegetation; 85/70 is its advice for snow and sand. With the preset, flight lines are now closer together: 22.5 m instead of 45 m for a 1-inch camera at 100 m. The superseded vector pinned the old line spacing.",
    },
    {
        "date": "2026-09-23",
        "kind": "fixed",
        "tools": ["drone.sensors.vlos"],
        "vectors": [],
        "summary": "Visual line of sight (version 1.2.0) now warns when the ground visibility is below 5 km, the least EASA's guidelines recommend. It gave no warning at 1 km or 0.3 km. Above 5 km it still counts only 5 km, but it now credits that cap to the LBA guidance EASA points to, and cites it; it wrongly called 5 km the most the EASA procedure assumes. No distance changes.",
    },
    {
        "date": "2026-09-23",
        "kind": "fixed",
        "tools": ["drone.power.battery-energy", "drone.links.link-budget", "drone.sensors.dataset-size", "drone.sensors.lidar-plan", "aviation.atmosphere.humidity", "aviation.performance.specific-range", "aviation.weather.taf-decode", "geodesy.magnetic.declination", "time.sun.events"],
        "vectors": [],
        "summary": "Plain-number results in a fixed unit now show that unit: the battery current reads 9.7 A where it read 9.7, and decibels, gigabytes, pulses per square meter, grams per kilogram, nautical miles per gallon, hours, nanoteslas, and minutes now carry their units too. The numbers themselves do not change. Each tool's patch version went up.",
    },
    {
        "date": "2026-09-23",
        "kind": "fixed",
        "tools": ["survey.curves.unequal-vertical-curve"],
        "vectors": [],
        "summary": "The unequal-tangent vertical curve's sentence said the curve passed, for example, \"96.25 ft under the PVI\", when 96.25 ft is the curve's elevation at the PVI station and the curve is 3.75 ft below the PVI. It now says \"At the PVI station it is at 96.25 ft, and the PVI is at 100 ft\". Version 1.0.1; no numbers change.",
    },
    {
        "date": "2026-09-23",
        "kind": "fixed",
        "tools": survey,
        "vectors": [],
        "summary": "Survey tools cite Ghilani and Wolf's Elementary Surveying, 16th edition (2021), but their method notes said \"Ghilani & Wolf 2018\". The notes now give 2021, the edition cited. No results change.",
    },
    {
        "date": "2026-09-23",
        "kind": "fixed",
        "tools": ["drone.photogrammetry.image-count", "drone.mission.survey-grid"],
        "vectors": [],
        "summary": "The worked example was titled a 600 m by 150 m field, but its corners are 602 m apart along the lines, which is why it gives 22 photos a line and 104 in all. The title now says 602 m by 150 m. No results change.",
    },
]
d['entries'] = new + d['entries']
open(p, 'w').write(json.dumps(d, indent=2, ensure_ascii=False) + '\n')
