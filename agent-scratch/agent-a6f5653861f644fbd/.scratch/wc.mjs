import { readFileSync, readdirSync } from 'node:fs';
const d = 'apps/web/src/content/learn/';
for (const f of readdirSync(d)) {
  const t = readFileSync(d + f, 'utf8');
  const [, fm, body] = t.split(/^---$/m);
  const g = (k) => (fm.match(new RegExp(`^${k}: (.*)$`, 'm')) || [])[1] || '';
  console.log(f, 'words', body.split(/\s+/).filter((w) => /[a-z]/i.test(w)).length, 'title', (g('title') + ' · geoprims').length, 'desc', g('description').length);
}
