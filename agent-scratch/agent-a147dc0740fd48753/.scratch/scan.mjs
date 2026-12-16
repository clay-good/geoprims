import { readFileSync } from "fs";
import { nodeHost } from "../packages/runtime/src/node.mjs";
const c = JSON.parse(readFileSync("dist/catalog/v1.json", "utf8"));
const h = nodeHost("./dist/wasm");
const walk = (props, prefix, out) => {
  for (const [k, v] of Object.entries(props || {})) {
    const p = prefix + k;
    if (v.type === "number" || v.type === "integer") out.push([p, v]);
    if (v.properties && !v.properties.unit) walk(v.properties, p + ".", out);
    if (v.items?.properties) walk(v.items.properties, p + "[].", out);
  }
  return out;
};
for (const t of c.tools) {
  const fields = walk(t.outputs.properties, "", []);
  const shown = new Map();
  for (const ex of t.examples || []) {
    try {
      const r = JSON.parse(await h.invoke(t.id, JSON.stringify(ex.input)));
      if (r.display) for (const [k, v] of Object.entries(r.display)) if (typeof v === "string" && /\d,\d{3}/.test(v)) shown.set(k, v);
    } catch (e) {}
  }
  for (const [p, v] of fields) {
    const pr = v["x-display-precision"];
    if (pr && pr.plain !== undefined) continue;
    console.log([t.id, p, v.title, (v.description || "").slice(0, 60), JSON.stringify(pr), shown.get(p) ?? ""].join(" | "));
  }
}
