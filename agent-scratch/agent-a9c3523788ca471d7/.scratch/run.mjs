import { nodeHost } from '../packages/runtime/src/node.mjs';
const h = nodeHost('./dist/wasm');
const [id, inp] = process.argv.slice(2);
const r = JSON.parse(await h.invoke(id, inp ?? '{}'));
console.log(JSON.stringify(r, null, 1));
