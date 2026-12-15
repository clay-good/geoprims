// Pixel-level regression fixture for the map's core layer vocabulary. Geometry
// tests prove where layers belong; this proves the renderer keeps their visual
// roles distinct: context is unfilled, results carry the accent, and selected
// cells use a light accent wash rather than reading as another solid area.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { chromium } from 'playwright';
import { web } from './site.mjs';

const FILES = { '/projection.js': 'src/lib/map/projection.js', '/render.js': 'src/lib/map/render.js' };

test('map layer roles keep their pixel-level visual treatment', { timeout: 120_000 }, async (t) => {
  const browser = await chromium.launch({ headless: true });
  t.after(() => browser.close());
  const page = await browser.newPage({ viewport: { width: 240, height: 160 }, deviceScaleFactor: 1 });
  await page.route('http://map-visual.local/**', (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><canvas width="240" height="160"></canvas>' });
    const file = FILES[path];
    return file ? route.fulfill({ contentType: 'text/javascript', body: readFileSync(join(web, file)) }) : route.fulfill({ status: 404 });
  });
  await page.goto('http://map-visual.local/');

  const pixels = await page.evaluate(async () => {
    const { draw } = await import('/render.js');
    const canvas = document.querySelector('canvas');
    const g = canvas.getContext('2d');
    const colors = {
      bg: 'rgb(243, 244, 241)', surface: 'rgb(255, 255, 255)', land: 'rgb(232, 235, 228)',
      line: 'rgb(201, 205, 196)', graticule: 'rgb(223, 226, 218)', muted: 'rgb(91, 97, 110)',
      text: 'rgb(21, 23, 28)', accent: 'rgb(181, 60, 10)', shadow: 'rgb(0, 0, 0)', sans: 'sans-serif',
    };
    const layers = [
      { kind: 'polygon', role: 'input', grid: true, gridKind: 'h3', rings: [[[-90, -50], [-30, -50], [-30, 10], [-90, 10]]] },
      { kind: 'polygon', role: 'result', cell: 'selected', rings: [[[10, -50], [70, -50], [70, 10], [10, 10]]] },
      { kind: 'line', role: 'result', points: [[-90, 50], [70, 50]] },
      { kind: 'point', role: 'result', points: [[0, 0]] },
    ];
    // One degree is one pixel, and moving suppresses contextual graticule and
    // casings so every sampled pixel belongs to the layer named beside it.
    draw(g, { mode: 'equirect', lon: 0, lat: 0, scale: 180 / Math.PI, width: 240, height: 160, moving: true }, null, layers, colors);
    const at = (x, y) => [...g.getImageData(x, y, 1, 1).data];
    return {
      background: at(15, 100),
      gridInterior: at(60, 100),
      gridEdge: at(30, 100),
      selectedCell: at(160, 100),
      resultLine: at(100, 30),
      resultPoint: at(125, 80),
    };
  });

  const near = (actual, expected, label) => {
    assert.ok(actual.every((value, i) => Math.abs(value - expected[i]) <= 2), `${label}: ${actual} != ${expected}`);
  };
  const background = [243, 244, 241, 255];
  assert.deepEqual(pixels.background, background);
  assert.deepEqual(pixels.gridInterior, background, 'grid context has no fill');
  assert.notDeepEqual(pixels.gridEdge, background, 'grid context still has an outline');
  near(pixels.selectedCell, [226, 192, 176, 255], 'selected cell accent wash');
  near(pixels.resultLine, [181, 60, 10, 255], 'result line accent');
  near(pixels.resultPoint, [181, 60, 10, 255], 'result point accent ring');
});

// Every other treatment the renderer gives a declared layer kind, each in its
// own patch of a one-pixel-per-degree canvas, sampled away from antialiased
// edges. Washes are checked against the alpha blend the renderer asks for, so
// a changed opacity, color role, or dash fails here rather than in review.
const KIND_FIXTURE = {
  // Declared visualization kind → the renderer treatment that draws it here.
  point: ['inputPoint', 'detailPoint'],
  'line-geodesic': ['inputLine', 'comparisonLine', 'greatCircle'],
  'line-rhumb': ['inputLine'],
  polyline: ['inputLine'],
  polygon: ['resultArea', 'inputArea', 'coverageOnce', 'coverageTwice'],
  bbox: ['resultArea'],
  'cell-set': ['neighborCell'],
};
// Drawn as SVG diagrams from core values and fixtured in test/diagrams.test.mjs
// and test/browser/diagrams.test.mjs, or not drawn at all.
const NOT_ON_THE_MAP = new Set(['vector-diagram', 'profile-chart', 'gauge', 'table-only']);

test('every layer kind a tool declares has a pixel fixture', { timeout: 120_000 }, async (t) => {
  const catalog = JSON.parse(readFileSync(join(web, '../../dist/catalog/v1.json'), 'utf8'));
  const declared = new Set(catalog.tools.flatMap((tool) => (tool.visualization ?? []).map((v) => v.kind)));
  const unfixtured = [...declared].filter((kind) => !KIND_FIXTURE[kind] && !NOT_ON_THE_MAP.has(kind));
  assert.deepEqual(unfixtured, [], 'a tool declares a layer kind this fixture does not draw');
  assert.ok(Object.keys(KIND_FIXTURE).every((kind) => declared.has(kind)), 'the fixture names a kind no tool declares');

  const browser = await chromium.launch({ headless: true });
  t.after(() => browser.close());
  const page = await browser.newPage({ viewport: { width: 240, height: 160 }, deviceScaleFactor: 1 });
  await page.route('http://map-visual.local/**', (route) => {
    const path = new URL(route.request().url()).pathname;
    const files = { ...FILES, '/raster-preview.mjs': 'src/lib/raster-preview.mjs' };
    if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><canvas width="240" height="160"></canvas>' });
    const file = files[path];
    return file ? route.fulfill({ contentType: 'text/javascript', body: readFileSync(join(web, file)) }) : route.fulfill({ status: 404 });
  });
  await page.goto('http://map-visual.local/');

  const seen = await page.evaluate(async () => {
    const { draw } = await import('/render.js');
    const { previewPixels } = await import('/raster-preview.mjs');
    const canvas = document.querySelector('canvas');
    const g = canvas.getContext('2d', { willReadFrequently: true });
    const colors = {
      bg: 'rgb(243, 244, 241)', surface: 'rgb(255, 255, 255)', land: 'rgb(232, 235, 228)',
      line: 'rgb(201, 205, 196)', graticule: 'rgb(223, 226, 218)', muted: 'rgb(91, 97, 110)',
      text: 'rgb(21, 23, 28)', accent: 'rgb(181, 60, 10)', shadow: 'rgb(0, 0, 0)', sans: 'sans-serif',
    };
    const view = { mode: 'equirect', lon: 0, lat: 0, scale: 180 / Math.PI, width: 240, height: 160, moving: true };
    const box = (w, s, e, n) => [[[w, s], [e, s], [e, n], [w, n]]];
    // x = 120 + lon, y = 80 - lat.
    draw(g, view, null, [
      { kind: 'polygon', role: 'result', rings: box(-110, 40, -70, 70) },
      { kind: 'polygon', role: 'input', rings: box(-60, 40, -20, 70) },
      { kind: 'polygon', role: 'coverage', rings: [...box(-10, 40, 30, 70), ...box(10, 40, 50, 70)] },
      { kind: 'polygon', role: 'input', cell: 'neighbor', weight: 0.8, rings: box(65, 40, 105, 70) },
      // Spans under 180° (a line takes the short way round), centered on
      // pixel rows so each is drawn at full ink rather than split over two.
      { kind: 'line', role: 'comparison', points: [[-100, -0.5], [70, -0.5]] },
      { kind: 'line', role: 'input', path: 'great-circle', points: [[-100, -20], [70, -20]] },
      { kind: 'line', role: 'input', points: [[-100, -40.5], [70, -40.5]] },
      { kind: 'point', role: 'input', points: [[-100, -65]] },
      { kind: 'point', role: 'detail', points: [[-60, -65]] },
    ], colors);
    const at = (x, y) => [...g.getImageData(x, y, 1, 1).data];
    const row = (y) => Array.from({ length: 150 }, (_, i) => at(30 + i, y));
    const out = {
      background: at(115, 140),
      resultArea: at(30, 25), resultEdge: at(10, 25),
      inputArea: at(80, 25),
      coverageOnce: at(120, 25), coverageTwice: at(140, 25),
      neighborCell: at(205, 25),
      comparisonLine: row(80), greatCircle: row(100), inputLine: row(120),
      inputPoint: at(20, 145), detailPoint: at(60, 145), detailPointEdge: at(64, 145),
    };

    // The sky plot: rings for the horizon and the elevation threshold, and the
    // sun's path in the accent where it is above the threshold.
    g.clearRect(0, 0, 240, 160);
    g.fillStyle = colors.bg;
    g.fillRect(0, 0, 240, 160);
    draw(g, view, null, [{ kind: 'sky', role: 'result', points: [[0, 0]], threshold: 30, samples: [[150, 40], [180, 60], [210, 40]] }], colors);
    out.skyPath = at(120, 104);
    out.skyCenter = at(120, 80);
    out.skyThresholdRing = Array.from({ length: 360 }, (_, d) => at(Math.round(120 + 48 * Math.sin(d * Math.PI / 180)), Math.round(80 - 48 * Math.cos(d * Math.PI / 180))));

    // The raster preview's pixels: below, at, and above zero, and no data.
    g.putImageData(new ImageData(previewPixels({ samples: Float64Array.of(-1, 0, 1, 0), valid: Uint8Array.of(1, 1, 1, 0) }, -1, 1), 4, 1), 0, 0);
    out.raster = [0, 1, 2, 3].map((x) => at(x, 0));
    return out;
  });

  const bg = [243, 244, 241];
  const blend = (under, over, alpha) => under.map((u, i) => u + (over[i] - u) * alpha);
  const accent = [181, 60, 10];
  const muted = [91, 97, 110];
  const near = (actual, expected, label, slack = 2) => {
    assert.ok(expected.every((value, i) => Math.abs(actual[i] - value) <= slack), `${label}: ${actual} != ${expected.map(Math.round)}`);
  };
  const share = (pixels, color) => pixels.filter((p) => color.every((v, i) => Math.abs(p[i] - v) <= 3)).length / pixels.length;

  near(seen.background, bg, 'background');
  near(seen.resultArea, blend(bg, accent, 0.14), 'a result area is an accent wash');
  near(seen.resultEdge, accent, 'a result area has an accent outline');
  near(seen.inputArea, blend(bg, muted, 0.14), 'an input area is a neutral wash');
  const once = blend(bg, accent, 0.07);
  near(seen.coverageOnce, once, 'one photo footprint');
  near(seen.coverageTwice, blend(once, accent, 0.07), 'two overlapping footprints read darker', 3); // two 8-bit composites round twice
  near(seen.neighborCell, blend(bg, accent, 0.08), 'a neighbor cell fades by its grid weight');
  assert.equal(share(seen.inputLine, muted), 1, 'an input line is solid and neutral');
  const dashed = share(seen.comparisonLine, muted);
  assert.ok(dashed > 0.4 && dashed < 0.8, `a comparison line is dashed (${dashed.toFixed(2)} inked)`);
  const dotted = share(seen.greatCircle, muted);
  assert.ok(dotted > 0.15 && dotted < 0.5, `the great circle is dotted (${dotted.toFixed(2)} inked)`);
  near(seen.inputPoint, muted, 'an input point is a solid neutral dot');
  near(seen.detailPoint, muted, 'a detail point is drawn');
  near(seen.detailPointEdge, bg, 'and drawn small');
  near(seen.skyPath, accent, 'the sun above the threshold is in the accent');
  near(seen.skyCenter, bg, 'the plot is not filled');
  // A one-pixel ring is antialiased, so count ink rather than exact color.
  const inked = seen.skyThresholdRing.filter((p) => bg.reduce((d, v, i) => d + Math.abs(p[i] - v), 0) > 60).length / 360;
  assert.ok(inked > 0.2 && inked < 0.8, `the threshold ring is drawn, dashed (${inked.toFixed(2)} inked)`);
  assert.deepEqual(seen.raster, [[35, 90, 160, 255], [240, 240, 235, 255], [30, 125, 95, 255], [218, 218, 218, 255]], 'raster preview: low, zero, high, and no data');
});
