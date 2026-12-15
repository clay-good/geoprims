// What the /licenses page renders (platform/data-assets, "Licensing and
// attribution"). The datasets come from the asset registry, so a new dataset
// cannot ship without its license and attribution appearing here.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

// The build runs from apps/web, the same way catalog.mjs resolves the repo.
const web = process.cwd();
const root = join(web, '../..');

export const siteLicense = { spdx: 'MIT', file: 'LICENSE' };

/** Every registered dataset, alphabetical by title. */
export const datasets = JSON.parse(readFileSync(join(root, 'assets/registry.json'), 'utf8')).assets
  .map(({ id, title, issuer, license, licenseUrl, attribution, sourceUrl }) => ({ id, title, issuer, license, licenseUrl, attribution, sourceUrl }))
  .sort((a, b) => a.title.localeCompare(b.title));

/** Every locked third-party package, generated as a CycloneDX SBOM. */
export const sbom = JSON.parse(readFileSync(join(root, 'data/sbom.cdx.json'), 'utf8'));
export const dependencies = sbom.components.map((entry) => ({
  ecosystem: entry.properties.find((property) => property.name === 'geoprims:ecosystem').value,
  name: entry.name,
  version: entry.version,
  license: entry.licenses[0].expression,
}));

/**
 * Datasets deliberately not used, with the reason
 * (platform/data-assets, "Exclusions").
 */
export const excluded = [
  {
    name: 'what3words',
    reason: 'Its address grid is proprietary and its licence forbids reimplementation, so there is no way to compute it here and show the work.',
  },
  {
    name: 'Enhanced Magnetic Model (EMM)',
    reason: 'Its high-resolution coefficients are far larger than the World Magnetic Model for a difference almost no practitioner needs, and it would push the offline download past its budget.',
  },
  {
    name: 'Copyrighted design tables (AASHTO, ASTM, and similar)',
    reason: 'Reproducing the tables would infringe. Tools that need a value from one cite the table and take the value as an input instead.',
  },
  {
    name: "Japan's datum transformation grids (GSI's TKY2JGD and PatchJGD parameter files)",
    reason: 'GSI releases them only with approval under the Survey Act, so they cannot be redistributed here. The 19 JGD2011 plane rectangular systems are offered as projections only.',
  },
  {
    name: 'Commercial basemap tiles',
    reason: 'Every tile request would tell a third party where you are looking. The map is drawn from public-domain Natural Earth data served from this site.',
  },
];
