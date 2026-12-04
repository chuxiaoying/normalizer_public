import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { createRequire } from 'node:module';
import { frontendScenario } from '../../../implementation/tools/scenarios/registry.mjs';

function record(value, name) {
  assert.ok(value && typeof value === 'object' && !Array.isArray(value), 'Expected a mapping: ' + name);
  return Object.entries(value);
}

// The CLI harness uses its locked dependency; read-only consumers supply their own.
const require = createRequire(import.meta.url);
export function parseFixtureYaml(source) {
  return require('../../../implementation/tools/frontend/node_modules/yaml/dist/index.js').parse(source);
}

function readYaml(root, file, parseYaml) {
  return parseYaml(readFileSync(join(root, file), 'utf8'));
}

function inventory(root, directory, include) {
  return readdirSync(join(root, directory), { recursive: true })
    .filter(include).sort();
}

function register(set, name, label) {
  assert.ok(!set.has(name), 'Duplicate ' + label + ': ' + name);
  set.add(name);
}

export const seedDirectory = 'tests/seeds';

export function loadSeeds(root, parseYaml = parseFixtureYaml) {
  const seeds = new Map();
  loadSeedTree(root, seeds, parseYaml);
  assert.ok(seeds.size > 0, 'The test seed tree is empty');
  const documents = inventory(root, seedDirectory, file => file.endsWith('/seed.yaml'));
  assert.deepEqual(documents, [...seeds.values()].sort(), 'Seed documents must follow the seed tree');
  return seeds;
}

function loadSeedTree(root, seeds, parseYaml) {
  const tree = readYaml(root, seedDirectory + '/seed-tree.yaml', parseYaml);
  assert.equal(tree.version, 1, 'Unsupported seed tree version');
  const nodeIds = new Set();

  function visit(nodes, parent, directory) {
    const titles = new Set();
    for (const [id, node] of record(nodes, 'seed tree children')) {
      assert.match(id, /^[a-z0-9]+(?:-[a-z0-9]+)*$/, 'Invalid seed tree directory: ' + id);
      const nodeDirectory = posix.join(directory, id);
      register(nodeIds, id, 'seed tree node');
      for (const [field] of record(node, id)) {
        assert.ok(['title', 'scope', 'children', 'seed'].includes(field)
          || (Object.hasOwn(node, 'seed') && ['primary_intent', 'expand'].includes(field)), 'Unknown seed tree field: ' + id + '.' + field);
      }
      assert.match(node.title, /\S/, 'Missing seed tree title: ' + id);
      assert.match(node.scope, /\S/, 'Missing seed tree scope: ' + id);
      register(titles, node.title, 'sibling title under ' + parent);
      const path = parent ? parent + '-' + node.title : node.title;
      if (Object.hasOwn(node, 'children')) {
        assert.ok(!Object.hasOwn(node, 'seed'), 'Only a leaf can bind a seed: ' + path);
        visit(node.children, path, nodeDirectory);
      } else if (Object.hasOwn(node, 'seed')) {
        assert.match(node.seed, /^[a-z0-9]+(?:-[a-z0-9]+)*$/, 'Expected one seed ID at leaf: ' + path);
        assert.match(node.primary_intent, /\S/, 'Missing primary intent: ' + path);
        assert.ok(Array.isArray(node.expand) && node.expand.length > 0
          && node.expand.every(rule => typeof rule === 'string' && rule.trim()), 'Missing expansion rules: ' + path);
        assert.ok(!seeds.has(node.seed), 'Primary seed must only be registered in the tree: ' + node.seed);
        seeds.set(node.seed, posix.join(nodeDirectory, 'seed.yaml'));
      }
    }
  }
  visit(tree.nodes, '', 'primary');
  const primaryCases = inventory(root, seedDirectory, file => file.startsWith('primary/') && !file.includes('/cases/') && file.endsWith('/case.yaml'));
  const expectedCases = [...seeds.values()].map(file => posix.join(posix.dirname(file), 'original/case.yaml'));
  assert.deepEqual(primaryCases, expectedCases.sort(), 'Primary fixtures must follow the seed tree');

  for (const [seed, relative] of seeds) {
    const doc = readYaml(root, posix.join(seedDirectory, relative), parseYaml);
    record(doc, relative);
    const fixture = readYaml(root, posix.join(seedDirectory, posix.dirname(relative), 'original/case.yaml'), parseYaml);
    const outcome = Object.hasOwn(fixture, 'reject') ? 'reject' : 'expected';
    const sections = ['input', 'preprocessing'];
    if (Object.hasOwn(doc, 'notes')) sections.push('notes');
    assert.deepEqual(Object.keys(doc).sort(), [...sections, outcome, 'entries'].sort(),
      'Invalid seed fields: ' + seed);
    for (const section of sections) {
      assert.match(doc[section], /\S/, 'Empty seed section: ' + seed + '.' + section);
    }
    assert.deepEqual(doc[outcome], fixture[outcome], 'Primary expectation differs: ' + seed);
  }
}

export function loadCases(root, seeds, parseYaml = parseFixtureYaml) {
  seeds ??= loadSeeds(root, parseYaml);
  const fixtureTrees = new Map();
  const cases = [];
  for (const [seedId, seedPath] of seeds) {
    const document = posix.join(seedDirectory, seedPath);
    const folder = posix.dirname(document);
    const fixtures = posix.join(folder, 'cases');
    const primaryDirectory = posix.join(folder, 'original');
    const primaryLocator = readYaml(root, primaryDirectory + '/case.yaml', parseYaml).entry;
    const entryDirectories = new Set();
    fixtureTrees.set(fixtures, entryDirectories);
    const {entries} = readYaml(root, document, parseYaml);
    let primaryMatched = false;
    for (const [key, binding] of record(entries, document + ': entries')) {
      assert.match(key, /^[\w.$-]+$/, 'Invalid entry directory: ' + key);
      assert.ok(key !== '.' && key !== '..', 'Invalid entry directory: ' + key);
      const {runner, entry, primary = false} = binding;
      assert.deepEqual(Object.keys(binding).sort(), primary ? ['entry', 'primary', 'runner'] : ['entry', 'runner'],
        'Unknown entry fields: ' + document + ' / ' + key);
      assert.equal(typeof primary, 'boolean', 'Invalid primary marker: ' + document + ' / ' + key);
      const scene = frontendScenario(runner) ? runner : undefined;
      assert.ok(scene || runner === 'source' || runner === 'module', 'Unknown test runner: ' + runner);
      const language = runner === 'source' ? 'java' : 'typescript';
      const syntax = runner === 'module'
        ? /^[\w-]+\.ts#[\w$]+(?:\.[\w$]+)*$/
        : scene ? /^[\w$]+$/ : /^[\w$]+(?:[.#][\w$]+)*$/;
      assert.match(entry, syntax, 'Invalid seed entry: ' + seedId + ' / ' + key);
      if (primary) {
        assert.ok(!primaryMatched, 'Multiple primary entries: ' + seedId);
        const [file, symbol] = primaryLocator.split('#');
        assert.ok(file.endsWith(language === 'java' ? '.java' : '.ts'), 'Primary language mismatch: ' + seedId);
        assert.equal(entry, runner === 'module' ? primaryLocator.replace(/^src\//, '') : symbol,
          'Primary locator mismatch: ' + seedId);
        primaryMatched = true;
      }
      if (!primary || existsSync(join(root, fixtures, key))) entryDirectories.add(key);
      cases.push({seedId, document, entry, entryKey:key, language, scene,
        caseDirectory: posix.join(fixtures, key), primaryDirectory: primary ? primaryDirectory : undefined});
    }
    assert.ok(primaryMatched, 'Primary entry missing: ' + seedId);
  }
  const catalogRoots = inventory(root, seedDirectory, file => file.endsWith('/cases') && !file.includes('/cases/') && !file.includes('/src/'));
  for (const folder of catalogRoots) assert.ok(fixtureTrees.has(posix.join(seedDirectory, folder)), 'Unexpected fixture root: ' + folder);
  for (const [fixtures, entries] of fixtureTrees) validateFixtureTree(root, fixtures, entries);
  return cases;
}

// The fixture loader validates the files below each registered entry.
function validateFixtureTree(root, fixtures, entryDirectories) {
  const directory = join(root, fixtures);
  const entries = existsSync(directory) ? readdirSync(directory, { withFileTypes: true }) : [];
  for (const entry of entries) {
    assert.ok(entry.isDirectory() && entryDirectories.has(entry.name),
      'Unexpected fixture path: ' + posix.join(fixtures, entry.name));
  }
  assert.deepEqual(entries.map(entry => entry.name).sort(), [...entryDirectories].sort(),
    'Missing fixture directory under ' + fixtures);
}
