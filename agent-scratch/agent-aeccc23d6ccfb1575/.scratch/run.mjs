import { nodeHost } from '../packages/runtime/src/node.mjs';
import { readFileSync } from 'node:fs';
const c = JSON.parse(readFileSync('./dist/catalog/v1.json','utf8'));
const h = nodeHost('./dist/wasm');
const [id, json, exi] = process.argv.slice(2);
const input = json && json !== '-' ? JSON.parse(json) : c.tools.find(t=>t.id===id).examples[Number(exi??0)].input;
const r = await h.invoke(id, JSON.stringify(input));
console.log(typeof r === 'string' ? r : JSON.stringify(r, null, 1));
