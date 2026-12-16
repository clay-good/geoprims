import { readFileSync } from 'node:fs';
for (const s of process.argv.slice(2)) {
  const h = readFileSync(`apps/web/dist/learn/${s}/index.html`, 'utf8');
  const art = /<article class="prose">([\s\S]*?)<\/article>/.exec(h)[1];
  const text = art.replace(/<\/(p|li|h2|tr|table)>/g, '\n').replace(/<[^>]+>/g, ' ').replace(/[ \t]+/g, ' ').replace(/&#x27;|&#39;/g, "'").replace(/&quot;/g, '"');
  console.log(`=== ${s}\n${text}`);
  const live = /<section class="learn-live"[\s\S]*?<\/section>/.exec(h)[0];
  console.log('LIVE:', /Try it: ([^<]+)/.exec(live)[1]);
  const src = /<section class="learn-sources"[\s\S]*?<\/section>/.exec(h)[0].replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ');
  console.log('SOURCES:', src.slice(0, 900));
}
