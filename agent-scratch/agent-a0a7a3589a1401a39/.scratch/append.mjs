// Append-only: adds the regression vectors for the fix-aviation-time defects.
import { readFileSync, appendFileSync } from 'node:fs';

const V = (tool, v) => {
  const p = `core/vectors/${tool}.jsonl`;
  const text = readFileSync(p, 'utf8');
  if (text.includes(`"id":"${v.id}"`)) throw new Error(`${tool} ${v.id} exists`);
  const sep = text.endsWith('\n') ? '' : '\n';
  const line = JSON.stringify({ id: v.id, input: v.input, expect: v.expect, source: v.source, sourceVersion: v.sourceVersion, tolerance: v.tolerance ?? {} });
  appendFileSync(p, `${sep}${line}\n`);
};

const PHAK = 'Hand computation of the PHAK wind components, headwind = W·cos θ and crosswind = W·sin θ, with θ = 90° or 180° (FAA-H-8083-25C, Aircraft Performance)';
V('aviation.wind.runway-components', {
  id: 'v022',
  input: { runway: '27', wind_direction: 360, wind_speed: 10 },
  expect: { 'result.headwind.value': 0, 'result.crosswind.value': 10, 'result.crosswind_from': 'right', summary: '10 kt crosswind from the right and no headwind or tailwind on runway 27.', ok: true },
  source: `${PHAK}: a wind straight across the runway has no headwind or tailwind component`,
  sourceVersion: 'FAA-H-8083-25C (2023)',
  tolerance: { 'result.headwind.value': { abs: 1e-9 }, 'result.crosswind.value': { abs: 1e-9 } },
});
V('aviation.wind.runway-components', {
  id: 'v023',
  input: { runway: '27', wind_direction: 90, wind_speed: 10, gust: 20 },
  expect: { 'result.crosswind.value': 0, 'result.crosswind_from': 'none', 'result.gust_crosswind.value': 0, 'result.headwind.value': -10, summary: 'No crosswind and 10 kt tailwind on runway 27.', ok: true },
  source: `${PHAK}: a wind straight down the runway from behind has no crosswind component`,
  sourceVersion: 'FAA-H-8083-25C (2023)',
  tolerance: { 'result.crosswind.value': { abs: 1e-9 }, 'result.gust_crosswind.value': { abs: 1e-9 }, 'result.headwind.value': { abs: 1e-9 } },
});
V('aviation.wind.heading-groundspeed', {
  id: 'v022',
  input: { course: 90, tas: 120, wind_direction: 90, wind_speed: 20 },
  expect: { 'result.wind_correction_angle.value': 0, 'result.groundspeed.value': 100, 'result.heading.value': 90, summary: 'Fly heading 90° for a groundspeed of 100 kt, with no wind correction.', ok: true },
  source: 'Hand computation of the PHAK wind triangle (FAA-H-8083-25C, Navigation): a direct headwind needs no correction, and groundspeed = TAS − W',
  sourceVersion: 'FAA-H-8083-25C (2023)',
  tolerance: { 'result.wind_correction_angle.value': { abs: 1e-9 }, 'result.groundspeed.value': { abs: 1e-9 }, 'result.heading.value': { abs: 1e-9 } },
});
V('aviation.weather.metar-decode', {
  id: 'v023',
  input: { report: 'KDEN 181753Z 30015G25KT 10SM FEW080 SCT200 30/08 A2980 RMK AO2 SLP052 T03000083' },
  expect: { 'result.altimeter.value': 29.8, 'display.altimeter': '29.80 inHg', 'result.groups.*.meaning': 'altimeter 29.80 inHg', ok: true },
  source: 'FAA Aviation Weather Handbook (FAA-H-8083-28B) section 24.4.3.11: the altimeter group codes tens, units, tenths, and hundredths of inches of mercury (A2992 is 29.92 inHg)',
  sourceVersion: 'FAA-H-8083-28B',
  tolerance: { 'result.altimeter.value': { abs: 1e-9 } },
});
V('aviation.altimetry.q-codes', {
  id: 'v016',
  input: { elevation: '5000 ft', altimeter: '29.80 inHg' },
  expect: { 'result.qnh.value': 29.8, 'display.qnh': '29.80 inHg', summary: 'QFE is 839.5 hPa and QNH is 29.80 inHg; the field\'s pressure altitude is 5,112 ft.', ok: true },
  source: 'FAA Aviation Weather Handbook (FAA-H-8083-28B) section 24.4.3.11: altimeter settings are given to hundredths of an inch of mercury; QFE and pressure altitude by the ISA relation as in v001 to v015',
  sourceVersion: 'FAA-H-8083-28B',
  tolerance: { 'result.qnh.value': { abs: 1e-9 } },
});
V('aviation.weather.fb-winds-decode', {
  id: 'v024',
  input: { report: '7799', level: '34000 ft' },
  expect: { 'result.winds.0.direction.value': 270, 'result.winds.0.speed.value': 199, 'result.winds.0.speed_bound': 'at-least', 'result.winds.0.text': '270° true at 199 kt or greater', 'meta.warnings.*.code': 'SPEED_AT_LEAST', ok: true },
  source: 'FAA Aviation Weather Handbook (FAA-H-8083-28B) section 27.2.1.1.1: forecast speeds of 200 kt or greater are coded as 199 kt; 7799 is decoded as 270° at 199 kt or greater',
  sourceVersion: 'FAA-H-8083-28B',
  tolerance: { 'result.winds.0.direction.value': { abs: 1e-9 }, 'result.winds.0.speed.value': { abs: 1e-9 } },
});
V('time.scale.utc-offset', {
  id: 'v024',
  input: { time: '2026-07-01T23:00Z', offset: 'America/Anchorage', direction: 'utc-to-local' },
  expect: { 'result.answer': '15:00 AKDT', 'result.local': '2026-07-01T15:00:00-08:00', summary: 'That is 15:00 AKDT.', ok: true },
  source: 'IANA tzdb 2026d America/Anchorage: AKDT is UTC−8 in July, so 2300Z is 15:00 local',
  sourceVersion: '2026d',
});
V('time.scale.utc-offset', {
  id: 'v025',
  input: { time: '2026-07-02T03:00Z', offset: 'America/Anchorage', direction: 'utc-to-local' },
  expect: { 'result.answer': '19:00 AKDT', 'result.local_date_change': '2026-07-01 (the previous day)', summary: 'That is 19:00 AKDT. The local date is 2026-07-01 (the previous day).', ok: true },
  source: 'IANA tzdb 2026d America/Anchorage: AKDT is UTC−8 in July, so 0300Z on July 2 is 19:00 on July 1 local',
  sourceVersion: '2026d',
});
V('time.sun.events', {
  id: 'v023',
  input: { lat: 61.2181, lon: -149.9003, date: '2026-06-21', offset: 'America/Anchorage' },
  expect: { 'result.civil_dawn': 'no-civil-twilight-begin', 'result.civil_dusk': 'no-civil-twilight-end', 'display.civil_dawn': 'None: the sun does not get low enough for civil twilight to begin', 'display.civil_dusk': 'None: the sun does not get low enough for civil twilight to end', ok: true },
  source: 'Hand computation of the sun\'s lowest altitude, latitude + declination − 90°: at Anchorage (61.22° N) on the June solstice (declination 23.44°) it is −5.34°, above the −6° civil twilight limit, so civil twilight neither begins nor ends',
  sourceVersion: 'Meeus, Astronomical Algorithms, 2nd edition',
});
V('time.sun.events', {
  id: 'v024',
  input: { lat: 71.29, lon: -156.79, date: '2026-06-21', offset: 'America/Anchorage' },
  expect: { 'result.sunrise': 'polar-day', 'result.state': 'polar-day', 'display.sunrise': 'Polar day: the sun stays up all day', summary: 'The sun stays up all day, so there is no sunrise or sunset.', ok: true },
  source: 'Hand computation of the sun\'s lowest altitude, latitude + declination − 90°: at Utqiagvik (71.29° N) on the June solstice (declination 23.44°) it is +4.73°, above the −0.833° sunrise altitude, so the sun does not set',
  sourceVersion: 'Meeus, Astronomical Algorithms, 2nd edition',
});
console.log('appended');
