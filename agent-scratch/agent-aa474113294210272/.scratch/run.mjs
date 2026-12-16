import { nodeHost } from '../packages/runtime/src/node.mjs';
const h = nodeHost('./dist/wasm');
const [id, input] = process.argv.slice(2);
const r = await h.invoke(id, input);
const o = JSON.parse(r);
if (process.env.FULL) console.log(JSON.stringify(o, null, 1));
else console.log(JSON.stringify(o).slice(0, 4000));
