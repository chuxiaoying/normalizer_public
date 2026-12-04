import YAML from 'yaml';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { loadSeedManifest, loadSeeds, seedDirectory } from '../../tests/e2e/harness/catalog.mjs';
import { loadFixtureEntries } from '../../tests/e2e/harness/fixtures.mjs';

export function loadSeedTests(root) {
  const seeds = loadSeeds(root, YAML.parse);
  const metadata = loadSeedManifest(root, seeds, YAML.parse);
  const { origins } = YAML.parse(readFileSync(join(root, seedDirectory, 'seed-origins.yaml'), 'utf8'));
  const documents = new Map();
  for (const [seedId, relative] of seeds) {
    if (origins[seedId]?.status === 'derived') continue;
    documents.set(seedDirectory + '/' + relative, { seedId, ...metadata.get(seedId), entries: [] });
  }
  for (const { seedId, entry, cases } of loadFixtureEntries(root, seeds, YAML.parse)) {
    const owner = origins[seedId]?.seed ?? seedId;
    documents.get(seedDirectory + '/' + seeds.get(owner)).entries.push({ entry, entryPageFile: cases[0].file, tests: cases });
  }
  return documents;
}
