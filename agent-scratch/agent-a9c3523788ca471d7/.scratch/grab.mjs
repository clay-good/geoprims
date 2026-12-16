// node grab.mjs URL regex [max]
const [url, re, max = '8'] = process.argv.slice(2);
const res = await fetch(url, { headers: { 'user-agent': 'Mozilla/5.0' } });
let t = await res.text();
t = t.replace(/<script[\s\S]*?<\/script>/g, ' ').replace(/<style[\s\S]*?<\/style>/g, ' ').replace(/<[^>]+>/g, ' ').replace(/&nbsp;/g, ' ').replace(/&amp;/g, '&').replace(/\s+/g, ' ');
const sentences = t.split(/(?<=[.!?])\s+/);
const rx = new RegExp(re, 'i');
let n = 0;
for (const s of sentences) if (rx.test(s)) { console.log('-', s.slice(0, 400)); if (++n >= +max) break; }
