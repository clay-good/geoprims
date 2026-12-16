import { nodeHost } from '../packages/runtime/src/node.mjs';
const h = nodeHost('./dist/wasm');
const turns = process.argv[2] ?? 'right';
let prev = '';
for (let hd = 0; hd < 360; hd += 1) {
  const r = JSON.parse(await h.invoke('aviation.ifr.hold-entry', JSON.stringify({ heading: `${hd} deg`, inbound_course: '360 deg', turns })));
  const key = r.display.entry + ' | ' + /boundary/.test(r.summary);
  if (key !== prev) { console.log(hd, r.display.relative_angle, key, '::', r.summary, r.meta.warnings.map((w) => w.message).join(' ')); prev = key; }
}
