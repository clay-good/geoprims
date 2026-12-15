# geoprims

**Exact, cited math for maps, flight, drones, and surveying. It runs on your device.**

Density altitude before a flight. Ground sample distance for a drone survey. A traverse closure, a UTM conversion, an H3 cell, sunrise at a field site. geoprims answers questions like these in a plain sentence, then shows how it got there.

- **For people:** a fast, free website. The answer comes first, with a map or diagram and a "How we got this" panel showing the formula with your numbers and its sources.
- **For AI agents:** a local MCP server that runs the same calculators and returns the same results, byte for byte. See [mcp/README.md](mcp/README.md).

## Why trust it

- **Accurate.** Reference methods, not shortcuts: Karney geodesics rather than haversine, checked against GeographicLib, PROJ, H3, WhiteboxTools, RichDEM, and published worked examples.
- **Cited.** Every result names its source, edition, and section. The build fails if a source goes out of date.
- **Honest.** Assumptions like datum, true vs. magnetic north, and rules of thumb show up as warnings, not fine print. Tools that pass full verification are marked stable; the rest say experimental.
- **Private.** No ads, accounts, tracking, or server-side math. Your inputs never leave your device.

## What it covers

Geodesy, navigation, geometry, aviation, drones, surveying, spatial indexing, raster and terrain, time, and units — with guided workflows that chain the calculators end to end, and explainers for the concepts behind them.

There are 527 tools, 457 of them past the stable bar and 70 experimental, across 10 topics, with 15 workflows and 41 explainers. The website tests check each of these numbers against the build, so a stale one fails.

There are two ways in, and only two: the website and the local MCP server. There is no hosted API, command-line tool, or published library.

## Progress

Live at [geoprims.com](https://geoprims.com) since September 23, 2026, and still growing. The plan and specs live in [`openspec/changes/`](openspec/changes/).

## Building it

You need [rustup](https://rustup.rs), binaryen's `wasm-opt`, and Node 22 or newer.

| Command | What it does |
|---|---|
| `npm run build` | Builds the Rust core to WebAssembly and writes the catalog into `dist/` |
| `npm run mcp` | Starts the MCP server from that local build (`node mcp/server.mjs`) |
| `npm run build:mcp` | Copies the build into `mcp/dist/`, the payload a release tag carries |
| `npm install --prefix apps/web` then `npm run build --prefix apps/web` | Builds the website into `apps/web/dist/` |
| `npm test` | The Rust tests and the JavaScript tests for the tools, the MCP server, and the report Worker |
| `npm test --prefix apps/web` | The website checks, against the built site |
| `npm run test:browser --prefix apps/web` | The Playwright browser suite, against the built site |

| Path | What |
|---|---|
| `core/` | The Rust calculators, one crate per domain |
| `apps/web/` | The website ([apps/web/README.md](apps/web/README.md)) |
| `mcp/` | The MCP server ([mcp/README.md](mcp/README.md)) |
| `worker/` | The problem-report Worker, the only server code (the site itself is static files) |
| `data/` | Citations, the sources ledger, reference data, and the glossary |
| `openspec/changes/` | The specs and task lists |

To contribute, start with [AGENTS.md](AGENTS.md).

## Disclaimer

geoprims is a planning and education aid. It is not certified for navigation and is not a legal survey. Check operational values against official sources, your aircraft's POH/AFM, and current regulations.

## License

[MIT](LICENSE)
