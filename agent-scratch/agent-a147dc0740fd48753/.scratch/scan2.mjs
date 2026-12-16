import { readFileSync, readdirSync } from "fs";
import { nodeHost } from "../packages/runtime/src/node.mjs";
const h = nodeHost("./dist/wasm");
const seen = new Set();
const re = /(EPSG|epoch|year|week|zone|resolution|level|code|SRID|WMM|IGRF|GPS|PRN|JD|MJD|section|township|range|sheet)\b[^.,;]{0,12}?\b\d{1,3}(,\d{3})+(\.\d+)?\b/gi;
for (const f of readdirSync("core/vectors")) {
  const id = f.replace(/\.jsonl$/, "");
  for (const line of readFileSync("core/vectors/" + f, "utf8").split("\n").filter(Boolean)) {
    const v = JSON.parse(line);
    let r;
    try { r = JSON.parse(await h.invoke(id, JSON.stringify(v.input))); } catch { continue; }
    if (!r.ok) continue;
    const texts = [r.summary ?? "", ...Object.values(r.display || {}).filter((x) => typeof x === "string")];
    for (const t of texts) for (const m of t.matchAll(re)) {
      const k = id + " | " + m[0];
      if (!seen.has(k)) { seen.add(k); console.log(k); }
    }
  }
}
