import {nodeHost} from "../packages/runtime/src/node.mjs";
const h = nodeHost("./dist/wasm");
const [id, input] = process.argv.slice(2);
const out = await h.invoke(id, input);
console.log(typeof out === "string" ? JSON.stringify(JSON.parse(out), null, 1) : JSON.stringify(out, null, 1));
