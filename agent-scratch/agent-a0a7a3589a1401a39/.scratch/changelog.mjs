import { readFileSync, writeFileSync } from 'node:fs';
const which = process.argv[2];
const p = 'data/changelog.json';
const text = readFileSync(p, 'utf8');
const entries = {
  aviation: [
    {
      date: '2026-09-23',
      kind: 'fixed',
      tools: ['aviation.wind.runway-components', 'aviation.wind.heading-groundspeed'],
      vectors: [],
      summary: 'A wind straight across the runway read "0 kt tailwind", and one straight down it read "0 kt crosswind from the none": float noise like −0.0000000000000018 kt was taken as a tailwind. Components under a billionth of a knot are now exactly zero, and the sentence says "no headwind or tailwind" or "No crosswind" whenever a component rounds to zero. The wind triangle said "a wind correction of 0° to the right" with no crosswind; it now says "with no wind correction". Runway wind components and the wind triangle are now version 1.0.1.',
    },
    {
      date: '2026-09-23',
      kind: 'fixed',
      tools: ['aviation.weather.metar-decode', 'aviation.altimetry.q-codes'],
      vectors: [],
      summary: 'An altimeter setting of A2980 showed as 29.8 inHg. Settings are given to hundredths (FAA-H-8083-28B section 24.4.3.11), so the METAR decoder and the QNH of the Q-codes tool now keep the trailing zero: 29.80 inHg. In hPa they read as before. The METAR decoder is now version 1.1.1 and the Q-codes tool 1.1.1.',
    },
    {
      date: '2026-09-23',
      kind: 'fixed',
      tools: ['aviation.weather.fb-winds-decode'],
      vectors: [],
      summary: 'The winds aloft code 7799 decoded as "270° true at 199 kt". FB forecasts code 200 kt and more as 199 kt (FAA-H-8083-28B section 27.2.1.1.1), so it now reads "270° true at 199 kt or greater", the row carries speed_bound "at-least", and the result has a SPEED_AT_LEAST note. The decoder is now version 1.1.0.',
    },
  ],
  time: [
    {
      date: '2026-09-23',
      kind: 'fixed',
      tools: ['time.scale.utc-offset'],
      vectors: [],
      summary: 'Converting UTC to local time, the sentence repeated the Zulu time you entered ("That is 2300Z.") instead of the answer. It now gives the local time and zone ("That is 15:00 AKDT."), and when the date changes it gives the local date. Two outputs are new: answer (the converted time in the direction asked) and local_date_change. Local to UTC reads as before. The tool is now version 1.1.0.',
    },
    {
      date: '2026-09-23',
      kind: 'fixed',
      tools: ['time.sun.events'],
      vectors: [],
      summary: 'Where a twilight or the sunrise does not happen, the page showed codes like "no-civil-twilight-begin" and "polar-day", and the sentence read "Sunrise is polar-day". The result keeps those documented codes for machines, but the page now shows plain words, like "None: the sun does not get low enough for civil twilight to begin", and the sentence says "The sun stays up all day, so there is no sunrise or sunset." The tool is now version 1.0.1.',
    },
  ],
}[which];
const marker = '  "entries": [\n';
if (!text.includes(marker)) throw new Error('marker');
const block = entries.map((e) => JSON.stringify(e, null, 2).replace(/^/gm, '    ')).join(',\n') + ',\n';
writeFileSync(p, text.replace(marker, marker + block));
console.log('ok');
