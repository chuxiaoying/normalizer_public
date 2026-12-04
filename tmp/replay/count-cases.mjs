import { realpathSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const root = realpathSync(process.argv[2]);
const load = file => import(pathToFileURL(resolve(root, file)));
const {loadFixtureEntries} = await load('tests/e2e/harness/fixtures.mjs');
const {loadJavaSyntaxCoverage} = await load('tests/e2e/harness/java-syntax-coverage.mjs');
const entries = [...loadFixtureEntries(root)];
loadJavaSyntaxCoverage(root, entries);
const count = entries.reduce((n, entry) => n + entry.cases.length, 0);
if (count <= 0) throw new Error('empty seed set');
const result = { count };
if (process.argv[3] === '--titles') {
  result.titles = entries.flatMap(({ seedId, entry, cases }) =>
    cases.map(fixture => [seedId, entry, fixture.name].join(' / ')));
}
console.log(JSON.stringify(result));
