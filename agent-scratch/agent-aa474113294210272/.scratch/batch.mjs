// Usage: node .scratch/batch.mjs calls.json  — file holds [[id, input, label?], ...]
import { readFileSync } from 'node:fs';
import { nodeHost } from '../packages/runtime/src/node.mjs';
const h = nodeHost('./dist/wasm');
const calls = JSON.parse(readFileSync(process.argv[2], 'utf8'));
for (const [id, input, label] of calls) {
  const o = JSON.parse(await h.invoke(id, JSON.stringify(input)));
  console.log(`--- ${label ?? ''} ${id} ${JSON.stringify(input)}`);
  if (!o.ok) { console.log(JSON.stringify(o).slice(0, 1500)); continue; }
  console.log('display:', JSON.stringify(o.display));
  console.log('summary:', o.summary);
  if (process.env.RESULT) console.log('result:', JSON.stringify(o.result).slice(0, 2500));
  if (o.meta?.warnings?.length) console.log('warnings:', o.meta.warnings.map((w) => w.code + ': ' + w.message).join(' | '));
}
