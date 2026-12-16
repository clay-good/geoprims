import { readFileSync } from "node:fs";
import { nodeHost } from "../packages/runtime/src/node.mjs";
const h = nodeHost("./dist/wasm");
const cases = JSON.parse(readFileSync(process.argv[2], "utf8"));
for (const [id, input] of cases) {
  const r = JSON.parse(await h.invoke(id, JSON.stringify(input)));
  console.log(id, "=>", r.summary ?? JSON.stringify(r.error));
  if (process.argv[3]) console.log("  display:", JSON.stringify(r.display), "\n  result:", JSON.stringify(r.result).slice(0, 700), "\n  warnings:", JSON.stringify(r.meta?.warnings?.map((w) => w.code)));
}
