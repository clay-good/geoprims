import glob
import re

want = {
    "drone.power.battery-energy": "1.0.1",
    "drone.links.link-budget": "1.0.1",
    "drone.sensors.dataset-size": "1.0.1",
    "drone.sensors.lidar-plan": "1.0.1",
    "aviation.atmosphere.humidity": "1.0.1",
    "aviation.performance.specific-range": "1.0.1",
    "geodesy.magnetic.declination": "1.0.1",
    "time.sun.events": "1.0.1",
}
done = set()
for f in glob.glob('core/crates/*/src/**/*.rs', recursive=True):
    s = open(f).read()
    o = s
    for tid, v in want.items():
        head = 'ToolDef = ToolDef {\n    id: "' + tid + '",\n'
        i = s.find(head)
        if i < 0:
            continue
        end = s.find('\n};', i)
        assert 'version:' not in s[i:end].split('inputs:')[0], tid
        j = i + len(head)
        s = s[:j] + f'    version: "{v}",\n' + s[j:]
        done.add(tid)
    if s != o:
        open(f, 'w').write(s)
print('missing', set(want) - done)

p = 'core/crates/gp-aviation/src/weather.rs'
s = open(p).read()
lines = s.split('\n')
assert lines[1772].strip() == 'version: "1.2.0",', lines[1772]
assert 'aviation.weather.taf-decode' in '\n'.join(lines[1765:1773])
lines[1772] = lines[1772].replace('1.2.0', '1.2.1')
open(p, 'w').write('\n'.join(lines))
