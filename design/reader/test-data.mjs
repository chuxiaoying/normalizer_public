import YAML from 'yaml';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { loadSeeds, seedDirectory } from '../../tests/tools/harness/catalog.mjs';
import { loadFixtureEntries } from '../../tests/tools/harness/fixtures.mjs';

export function loadSeedTests(root) {
  const seeds = loadSeeds(root, YAML.parse);
  const documents = new Map();
  for (const relative of seeds.values()) documents.set(seedDirectory + '/' + relative, new Map());
  for (const { document, cases:[test] } of loadFixtureEntries(root, seeds, YAML.parse)) {
    const groups = documents.get(document);
    const key = test.runner + ' · ' + test.entry;
    if (!groups.has(key)) groups.set(key, { entry:test.entry, runner:test.runner, tests:[] });
    test.manifestContents = Object.fromEntries(test.manifests.map(file =>
      [file, readFileSync(join(root, test.directory, file), 'utf8')]));
    groups.get(key).tests.push(test);
  }
  return documents;
}
