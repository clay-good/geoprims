// usage: node .scratch/dump.mjs id [inputJSON]
import { readFileSync } from 'node:fs';
import { nodeHost } from '../packages/runtime/src/node.mjs';
const c = JSON.parse(readFileSync('./dist/catalog/v1.json', 'utf8'));
const h = nodeHost('./dist/wasm');
const [id, input, full] = process.argv.slice(2);
const t = c.tools.find((x) => x.id === id);
const ex = t.examples.find((e) => e.id === t['x-primary-example']) ?? t.examples[0];
if (!input) {
  console.log('=====', id, t.stability, 'primary:', ex.id);
  console.log('SUMMARY', t.summary);
  console.log('REFS', JSON.stringify(t.references, null, 1));
  console.log('EXAMPLES\n' + t.examples.map((e) => `${e.id}: ${e.title ?? ''} ${JSON.stringify(e.input)}`).join('\n'));
  console.log('INPUTS', JSON.stringify(t.inputs.properties, null, 0).slice(0, 3000));
}
const r = JSON.parse(await h.invoke(id, input || JSON.stringify(ex.input)));
console.log('RESULT', JSON.stringify(r, null, 1).slice(0, full ? 20000 : 5000));
