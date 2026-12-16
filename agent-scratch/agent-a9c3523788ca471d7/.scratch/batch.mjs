import { nodeHost } from '../packages/runtime/src/node.mjs';
import { readFileSync } from 'node:fs';
const h = nodeHost('./dist/wasm');
const lines = readFileSync(process.argv[2], 'utf8').split('\n').filter((l) => l.trim() && !l.startsWith('#'));
const full = process.argv[3] === 'full';
for (const l of lines) {
  const i = l.indexOf(' ');
  const id = l.slice(0, i), inp = l.slice(i + 1);
  const r = JSON.parse(await h.invoke(id, inp));
  console.log('>>', id, inp);
  if (full) { console.log(JSON.stringify(r.ok ? { result: r.result, summary: r.summary, display: r.display, warnings: r.meta.warnings, model: r.meta.model, accuracy: r.meta.accuracy } : r.error)); continue; }
  console.log(r.ok ? JSON.stringify({ summary: r.summary, display: r.display, warnings: r.meta.warnings.map((w) => w.message ?? w) }) : JSON.stringify(r.error));
}
