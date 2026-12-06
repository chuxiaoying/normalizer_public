import YAML from 'yaml';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { loadSeeds } from '../../tests/tools/harness/catalog.mjs';
import { loadFixtureEntries } from '../../tests/tools/harness/fixtures.mjs';

export function loadSeedTests(root, anchors, onInvalidDesignReference) {
  const documents = new Map();
  const seeds = loadSeeds(root, YAML.parse, anchors, {onInvalidDesignReference});
  for (const { document, primary, cases:[test] } of loadFixtureEntries(root, {seeds, parseYaml:YAML.parse, allowMissingReferences:true})) {
    if (!documents.has(document)) documents.set(document, { variants:[] });
    const seed = documents.get(document);
    test.manifestContents = Object.fromEntries(test.manifests.map(file =>
      [file, readFileSync(join(root, test.directory, file), 'utf8')]));
    if (primary) seed.primary = test;
    else seed.variants.push(test);
  }
  return documents;
}
