import { nodeHost } from '../packages/runtime/src/node.mjs';
import { readFileSync } from 'node:fs';
const c = JSON.parse(readFileSync('./dist/catalog/v1.json', 'utf8'));
const h = nodeHost('./dist/wasm');
const args = process.argv.slice(2);
for (let i = 0; i < args.length; i++) {
  const id = args[i];
  let input;
  if (args[i + 1] && args[i + 1].startsWith('{')) input = JSON.parse(args[++i]);
  else if (args[i + 1] && /^\d+$/.test(args[i + 1])) input = c.tools.find((t) => t.id === id).examples[Number(args[++i])].input;
  else input = c.tools.find((t) => t.id === id).examples[0].input;
  const r = JSON.parse(await h.invoke(id, JSON.stringify(input)));
  console.log('===', id);
  if (!r.ok) { console.log(JSON.stringify(r)); continue; }
  console.log(r.summary);
  console.log(JSON.stringify(r.display));
  console.log('model:', r.meta?.model);
  console.log('warn:', JSON.stringify(r.meta?.warnings?.map((w) => w.code + ': ' + w.message)));
  if (process.env.FULL) console.log(JSON.stringify(r.result));
}
