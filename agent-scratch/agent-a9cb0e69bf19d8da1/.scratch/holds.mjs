import { nodeHost } from '../packages/runtime/src/node.mjs';
const h = nodeHost('./dist/wasm');
const cases = [
  [110, 360, 'right'], [113, 360, 'right'], [150, 360, 'right'], [180, 360, 'right'], [210, 360, 'right'],
  [250, 360, 'right'], [290, 360, 'right'], [330, 360, 'right'], [90, 360, 'left'], [270, 360, 'left'], [234, 234, 'right'],
];
for (const [hd, ib, turns] of cases) {
  const r = JSON.parse(await h.invoke('aviation.ifr.hold-entry', JSON.stringify({ heading: `${hd} deg`, inbound_course: `${ib} deg`, turns })));
  console.log(hd, ib, turns, r.display.relative_angle, r.display.teardrop_heading, '::', r.summary);
}
