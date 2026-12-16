import { readFileSync } from 'node:fs';
const d = 'apps/web/dist/';
const has = (f, s) => console.log(f, s.slice(0, 40), readFileSync(d + f, 'utf8').includes(s));
has('units/index.html', 'Unit converters for the quantities');
has('indexing/index.html', 'Spatial indexes turn');
has('units/length/index.html', 'the international foot are not the same');
has('indexing/h3/resolution-chooser/index.html', 'href="/learn/h3-resolution/"');
has('drone/power/battery-energy/index.html', 'href="/learn/drone-flight-time/"');
for (const s of ['drone-flight-time', 'part-107-altitude-limit', 'visual-line-of-sight', 'h3-resolution', 'map-tiles-and-quadkeys', 'geohash-explained']) {
  const h = readFileSync(`${d}learn/${s}/index.html`, 'utf8');
  const b = /<article class="prose">([\s\S]*?)<\/article>/.exec(h)[1];
  const t = b.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ');
  if (process.argv[2] === s) console.log(t);
  console.log(s, t.split(' ').length, /<title>([^<]*)/.exec(h)[1], /Planning and education aid/.test(h));
}
