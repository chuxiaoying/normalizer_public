import YAML from 'yaml';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { loadSeeds, seedDirectory } from '../../tests/e2e/harness/catalog.mjs';
import { loadFixtureEntries } from '../../tests/e2e/harness/fixtures.mjs';

export function loadSeedTests(root) {
  const seeds = loadSeeds(root, YAML.parse);
  const documents = new Map();
  for (const relative of seeds.values()) {
    if (relative.startsWith('primary/')) documents.set(seedDirectory + '/' + relative, { entries: [] });
  }
  for (const { seedId, entry, language, scene, document, cases } of loadFixtureEntries(root, seeds, YAML.parse)) {
    for (const test of cases) {
      test.manifestContents = Object.fromEntries(test.manifests.map(file =>
        [file, readFileSync(join(root, test.directory, file), 'utf8')]));
    }
    documents.get(document).entries.push({ entry, runner: scene || language, seedId, tests: cases });
  }
  return documents;
}
