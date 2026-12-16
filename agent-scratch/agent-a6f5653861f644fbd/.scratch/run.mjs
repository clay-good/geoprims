import { nodeHost } from '../packages/runtime/src/node.mjs';
import { readFileSync } from 'node:fs';
const cat = JSON.parse(readFileSync('./dist/catalog/v1.json', 'utf8'));
const h = nodeHost('./dist/wasm');
const [id, input, full] = process.argv.slice(2);
let inp = input;
if (!inp || /^\d+$/.test(inp)) inp = JSON.stringify(cat.tools.find((t) => t.id === id).examples[Number(inp ?? 0)].input);
const r = await h.invoke(id, inp);
const o = typeof r === 'string' ? JSON.parse(r) : r;
if (!o.ok) { console.log(JSON.stringify(o, null, 1)); process.exit(); }
console.log(JSON.stringify(full ? o : { summary: o.summary, display: o.display, result: o.result, warnings: o.meta.warnings }, null, 1));
