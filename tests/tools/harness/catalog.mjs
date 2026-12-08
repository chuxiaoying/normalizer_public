import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { createRequire } from 'node:module';
import { collectDesignAnchors, designReference, outlinePath, parseOutline } from '../../../design/outline.mjs';

const require = createRequire(import.meta.url);
export function parseFixtureYaml(source) {
  return require('../../../implementation/tools/frontend/node_modules/yaml/dist/index.js').parse(source);
}

function record(value, name) {
  assert.ok(value && typeof value === 'object' && !Array.isArray(value), 'Expected a mapping: ' + name);
  return Object.entries(value);
}

const directoryName = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
export const referencePrefix = /\[\s*ref\s*:/i;
export const expansionReference = /\[ref:(exp-\d+)\]/g;
export const seedDirectory = 'tests/e2e/seed_tree';
export const seedTreePath = 'tests/e2e/seed-tree.yaml';

export function loadSeeds(root, parseYaml = parseFixtureYaml, anchors, {
  onMissingDesignReference,
  onInvalidDesignReference,
} = {}) {
  anchors ??= collectDesignAnchors(parseOutline(readFileSync(join(root, outlinePath), 'utf8'), parseYaml));
  const tree = parseYaml(readFileSync(join(root, seedTreePath), 'utf8'));
  assert.equal(tree.version, 1, 'Unsupported seed tree version');
  const seeds = new Map();

  function visit(nodes, parent) {
    const titles = new Set();
    for (const [id, node] of record(nodes, 'seed tree children')) {
      const relative = posix.join(parent, id);
      assert.match(id, directoryName, 'Invalid seed tree directory: ' + relative);
      for (const [field] of record(node, relative)) {
        assert.ok(['title', 'scope', 'children'].includes(field), 'Unknown seed tree field: ' + relative + '.' + field);
      }
      assert.match(node.title, /\S/, 'Missing seed tree title: ' + relative);
      assert.match(node.scope, /\S/, 'Missing seed tree scope: ' + relative);
      assert.ok(!titles.has(node.title), 'Duplicate sibling title: ' + node.title);
      titles.add(node.title);
      if (Object.hasOwn(node, 'children')) {
        visit(node.children, relative);
      } else {
        const document = relative + '/seed.yaml';
        const file = join(root, seedDirectory, document);
        if (!existsSync(file)) continue; // A leaf without a seed document is reserved.
        const data = parseYaml(readFileSync(file, 'utf8'));
        assert.deepEqual(record(data, document).map(([key]) => key).sort(), ['expand', 'intent'],
          'Seed documents contain intent and expansion rules: ' + document);
        assert.match(data.intent, /\S/, 'Missing seed intent: ' + document);
        const references = [...data.intent.matchAll(designReference)];
        const statement = data.intent.replace(designReference, '');
        assert.ok(!referencePrefix.test(statement), 'Malformed design reference: ' + document);
        assert.match(statement, /[\p{L}\p{N}]/u, 'Design citation needs a proof statement: ' + document);
        if (!references.length) {
          if (onMissingDesignReference) onMissingDesignReference(document);
          else assert.fail('Missing inline design reference: ' + document);
        }
        for (const [, id] of references) {
          if (anchors.has(id)) continue;
          const issue = 'Unknown design anchor ' + id + ' in ' + document;
          if (onInvalidDesignReference) onInvalidDesignReference(issue);
          else assert.fail(issue);
        }
        assert.ok(Array.isArray(data.expand) && data.expand.length,
          'Missing seed expansion rules: ' + document);
        const ids = new Set();
        for (const item of data.expand) {
          assert.deepEqual(record(item, document).map(([key]) => key).sort(), ['id', 'rule']);
          assert.match(item.id, /^exp-\d+$/, document);
          assert.match(item.rule, /\S/, document);
          assert.ok(!ids.has(item.id), 'Duplicate expansion anchor ' + item.id + ' in ' + document);
          ids.add(item.id);
        }
        seeds.set(relative, document);
      }
    }
  }

  visit(tree.nodes, '');
  assert.ok(seeds.size, 'The test seed tree is empty');
  const documents = readdirSync(join(root, seedDirectory), {recursive:true})
    .filter(file => file.endsWith('/seed.yaml')).sort();
  assert.deepEqual(documents, [...seeds.values()].sort(), 'Seed documents must follow the seed tree');
  return seeds;
}

export function loadCases(root, seeds, parseYaml = parseFixtureYaml) {
  seeds ??= loadSeeds(root, parseYaml);
  const cases = [];
  for (const [seedPath, relative] of seeds) {
    const document = posix.join(seedDirectory, relative);
    const folder = posix.dirname(document);
    const primary = folder + '/original';
    cases.push({seedPath, document, name:'original', primary:true, directory:primary});

    const expansions = folder + '/cases';
    const entries = existsSync(join(root, expansions))
      ? readdirSync(join(root, expansions), {withFileTypes:true}).sort((a, b) => a.name.localeCompare(b.name))
      : [];
    for (const entry of entries) {
      assert.ok(entry.isDirectory() && directoryName.test(entry.name) && entry.name !== 'original',
        'Invalid expansion directory: ' + expansions + '/' + entry.name);
      cases.push({seedPath, document, name:entry.name, primary:false, directory:expansions + '/' + entry.name});
    }
  }
  const actual = readdirSync(join(root, seedDirectory), {recursive:true})
    .filter(file => file.endsWith('/case.yaml') && !file.includes('/project/')).sort();
  const expected = cases.map(({directory}) => posix.relative(seedDirectory, directory) + '/case.yaml').sort();
  assert.deepEqual(actual, expected, 'Case files must follow the seed tree');
  return cases;
}
