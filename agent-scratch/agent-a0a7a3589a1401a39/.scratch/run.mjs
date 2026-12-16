import { nodeHost } from "../packages/runtime/src/node.mjs";
const h = nodeHost("./dist/wasm");
const [id, input] = process.argv.slice(2);
const r = await h.invoke(id, input);
console.log(typeof r === "string" ? JSON.stringify(JSON.parse(r), null, 1) : JSON.stringify(r, null, 1));
