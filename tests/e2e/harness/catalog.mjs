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
  const seeds = new Map(record(readYaml(root, seedDirectory + '/seeds.yaml', parseYaml), 'test seeds'));
  const leaves = loadSeedTree(root, seeds, parseYaml);
  assert.ok(seeds.size > 0, 'The test seed catalog is empty');

  const documents = new Set();
  for (const [id, relative] of seeds) {
    assert.match(id, /^[a-z0-9]+(?:-[a-z0-9]+)*$/, 'Invalid seed ID');
    register(documents, relative, 'seed document');
  }
  const ledger = readYaml(root, seedDirectory + '/seed-origins.yaml', parseYaml);
  assert.equal(ledger.version, 1, 'Unsupported seed origins version');
  assert.match(ledger.baseline, /^[a-f0-9]{40}$/, 'Missing legacy seed baseline');
  const firstSources = new Set();
  const origins = new Map(record(ledger.origins, 'legacy seed origins'));
  for (const [oldId, origin] of origins) {
    assert.match(origin.source, /^(topics|compositions)\/[a-z0-9-]+\/[a-z0-9-]+\.md$/, 'Invalid legacy source: ' + oldId);
    if (origin.status === 'pending') {
      assert.equal(seeds.get(oldId), origin.source, 'Pending legacy document changed: ' + oldId);
      assert.ok(!leaves.has(oldId) && !origin.seed && !origin.case, 'Pending seed has a destination: ' + oldId);
      continue;
    }
    const leaf = leaves.get(origin.seed);
    assert.ok(leaf, 'Unknown destination seed for ' + oldId);
    if (origin.status === 'primary') register(firstSources, origin.seed, 'first source');
    else if (origin.status === 'merged') {
      assert.match(origin.contribution, /\S/, 'Missing copied contribution: ' + oldId);
      assert.ok(leaf.source.includes(origin.contribution) || leaf.expand.includes(origin.contribution),
        'Contribution missing from destination seed: ' + oldId);
    } else {
      assert.equal(origin.status, 'derived', 'Unknown origin disposition: ' + oldId);
      assert.match(origin.case, /^cases\/[a-z0-9-]+\/[\w.$-]+\/[a-z0-9-]+\/case\.yaml$/, 'Invalid derived case: ' + oldId);
      assert.equal(posix.normalize(origin.case), origin.case, 'Invalid derived case: ' + oldId);
      const registration = origin.case.split('/')[1];
      assert.ok(registration === origin.seed || registration === oldId, 'Derived case belongs to another seed: ' + oldId);
      // A derived example can retain its historical CLI registration and fixture directory.
      if (registration === oldId) {
        assert.ok(!seeds.has(oldId), 'Derived registration duplicates a tree leaf: ' + oldId);
        assert.ok(existsSync(join(root, seedDirectory, origin.source)), 'Missing derived source: ' + oldId);
        seeds.set(oldId, origin.source);
      }
      readYaml(root, posix.join(seedDirectory, posix.dirname(seeds.get(origin.seed)), origin.case), parseYaml);
    }
    if (existsSync(join(root, seedDirectory, origin.source))) documents.add(origin.source);
  }
  for (const seed of seeds.keys()) {
    if (leaves.has(seed)) assert.ok(firstSources.has(seed), 'Primary seed missing from ledger: ' + seed);
    else assert.ok(['pending', 'derived'].includes(origins.get(seed)?.status), 'Unclassified registration: ' + seed);
  }
  const published = inventory(root, seedDirectory, file => file.endsWith('.md') && !/(^|\/)README\.md$/.test(file));
  assert.deepEqual([...documents].sort(), published, 'Test seed catalog must cover all seed documents');

  return seeds;
}

function loadSeedTree(root, seeds, parseYaml) {
  const tree = readYaml(root, seedDirectory + '/seed-tree.yaml', parseYaml);
  assert.equal(tree.version, 1, 'Unsupported seed tree version');
  const nodeIds = new Set();
  const leaves = new Map();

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
        assert.equal(typeof node.seed, 'string', 'Expected one seed ID at leaf: ' + path);
        assert.ok(!leaves.has(node.seed), 'Seed assigned to multiple leaves: ' + node.seed);
        assert.match(node.primary_intent, /\S/, 'Missing primary intent: ' + path);
        assert.ok(Array.isArray(node.expand) && node.expand.length > 0
          && node.expand.every(rule => typeof rule === 'string' && rule.trim()), 'Missing expansion rules: ' + path);
        assert.ok(!seeds.has(node.seed), 'Primary seed must only be registered in the tree: ' + node.seed);
        seeds.set(node.seed, posix.join(nodeDirectory, 'seed.md'));
        leaves.set(node.seed, { ...node, path });
      }
    }
  }
  visit(tree.nodes, '', 'primary');
  const primaryCases = inventory(root, seedDirectory, file => file.startsWith('primary/') && !file.includes('/cases/') && file.endsWith('/case.yaml'));
  const expectedCases = [...leaves.keys()].map(seed => posix.join(posix.dirname(seeds.get(seed)), 'original/case.yaml'));
  assert.deepEqual(primaryCases, expectedCases.sort(), 'Primary fixtures must follow the seed tree');

  for (const [seed, relative] of seeds) {
    const source = readFileSync(join(root, seedDirectory, relative), 'utf8');
    const labels = [...source.matchAll(/^\*\*测试意图分类\*\*([^\r\n]*)$/gm)].map(match => match[1].trim());
    const leaf = leaves.get(seed);
    assert.deepEqual(labels, leaf ? [leaf.path] : [], 'Seed tree and document disagree: ' + seed);
    if (leaf) {
      leaf.source = source;
      assert.ok(source.includes(leaf.primary_intent), 'Seed document lacks primary intent: ' + seed);
      const fixture = readYaml(root, posix.join(seedDirectory, posix.dirname(relative), 'original/case.yaml'), parseYaml);
      const blocks = [...source.matchAll(/^```yaml\r?\n([\s\S]*?)\r?\n```$/gm)];
      assert.equal(blocks.length, 1, 'Expected exactly one primary expectation: ' + seed);
      assert.deepEqual(parseYaml(blocks[0][1]), fixture.expected ?? fixture.reject, 'Primary expectation differs: ' + seed);
    }
  }
  return leaves;
}

export function loadSeedManifest(root, seeds, parseYaml = parseFixtureYaml) {
  seeds ??= loadSeeds(root, parseYaml);
  const manifest = readYaml(root, seedDirectory + '/seed-manifest.yaml', parseYaml);
  assert.equal(manifest.version, 1, 'Unsupported seed manifest version');
  const topics = new Map(record(manifest.topics, 'topic registry'));
  const compositions = new Map(record(manifest.compositions, 'composition registry'));
  assert.ok(topics.size > 0, 'The topic registry is empty');
  assert.ok(compositions.size > 0, 'The composition registry is empty');
  for (const [id, entry] of [...topics, ...compositions]) {
    assert.match(id, /^[a-z0-9]+(?:-[a-z0-9]+)*$/, 'Invalid registry ID: ' + id);
    assert.ok(entry && typeof entry.path === 'string', 'Invalid registry entry: ' + id);
    assert.match(entry.path, /^(topics|compositions)\/[a-z0-9]+(?:-[a-z0-9]+)*$/, 'Invalid registry path: ' + id);
    assert.ok(existsSync(join(root, seedDirectory, entry.path, 'README.md')), 'Missing registry README: ' + id);
  }
  const topicIds = new Set(topics.keys());
  const compositionIds = new Set(compositions.keys());
  const records = record(manifest.seeds, 'seed metadata');
  assert.deepEqual(records.map(([id]) => id).sort(), [...seeds.keys()].sort(),
    'Seed metadata must cover every test seed exactly once');
  const metadata = new Map();
  const knownKinds = new Set(['topic', 'composition', 'basic']);
  for (const [id, value] of records) {
    assert.ok(value && typeof value === 'object' && !Array.isArray(value), 'Invalid seed metadata: ' + id);
    assert.ok(knownKinds.has(value.kind), 'Invalid seed kind for ' + id);
    assert.match(value.topic, /^[a-z0-9]+(?:-[a-z0-9]+)*$/, 'Invalid seed topic for ' + id);
    if (value.kind === 'composition') assert.ok(compositionIds.has(value.topic), 'Unknown composition topic for ' + id);
    else assert.ok(topicIds.has(value.topic), 'Unknown topic for ' + id);
    const registry = value.kind === 'composition' ? compositions : topics;
    const directory = registry.get(value.topic).path;
    assert.ok(seeds.get(id).startsWith('primary/') || seeds.get(id).startsWith(directory + '/'), 'Test seed must live in its registered topic: ' + id);
    const related = value.related ?? [];
    assert.ok(Array.isArray(related), 'Seed related topics must be a list: ' + id);
    assert.equal(new Set(related).size, related.length, 'Duplicate related topic: ' + id);
    assert.ok(!related.includes(value.topic), 'Seed topic cannot relate to itself: ' + id);
    for (const topic of [value.topic, ...related]) {
      assert.match(topic, /^[a-z0-9]+(?:-[a-z0-9]+)*$/, 'Invalid related topic for ' + id);
      if (topic !== value.topic || value.kind !== 'composition') {
        assert.ok(topicIds.has(topic), 'Unknown related topic for ' + id);
      }
    }
    if (value.kind === 'composition') {
      assert.ok(related.length >= 2, 'Composition seed needs at least two related topics: ' + id);
    }
    metadata.set(id, { kind: value.kind, topic: value.topic, related, directory });
  }
  return metadata;
}

function loadSeedPlan(root, seeds, seedMetadata, parseYaml) {
  const plan = readYaml(root, seedDirectory + '/seed-plan.yaml', parseYaml);
  assert.equal(plan.version, 1, 'Unsupported seed plan version');
  assert.ok(plan.model && Number.isInteger(plan.model.total), 'Seed plan needs a total');
  const manifest = readYaml(root, seedDirectory + '/seed-manifest.yaml', parseYaml);
  const topicIds = new Set(Object.keys(manifest.topics ?? {}));
  const records = new Map();
  const addGroup = (kind, topic, group) => {
    assert.ok(group && Array.isArray(group.seeds), 'Seed plan group needs seeds: ' + topic);
    if (kind === 'composition') {
      assert.ok(Array.isArray(group.topics) && group.topics.length >= 2, 'Composition group needs related topics: ' + topic);
      assert.equal(new Set(group.topics).size, group.topics.length, 'Duplicate composition topic: ' + topic);
      for (const related of group.topics) assert.ok(topicIds.has(related), 'Unknown composition topic reference: ' + related);
    }
    for (const item of group.seeds) {
      assert.ok(item && typeof item.id === 'string', 'Seed plan entry needs an ID: ' + topic);
      assert.match(item.id, /^[a-z0-9]+(?:-[a-z0-9]+)*$/, 'Invalid seed plan ID: ' + item.id);
      assert.ok(!records.has(item.id), 'Duplicate seed plan ID: ' + item.id);
      assert.ok(['seeded', 'planned'].includes(item.status), 'Invalid seed plan status: ' + item.id);
      assert.ok(typeof item.focus === 'string' && item.focus.length > 0, 'Seed plan entry needs a focus: ' + item.id);
      if (item.status === 'seeded') assert.ok(['covered', 'pending'].includes(item.test_status), 'Seeded entry needs test status: ' + item.id);
      else assert.ok(item.test_status === undefined, 'Planned entry cannot have test status: ' + item.id);
      assert.ok(!Object.hasOwn(item, 'review_status'), 'Review evidence belongs outside the seed plan: ' + item.id);
      records.set(item.id, { kind, topic, status: item.status, testStatus: item.test_status, focus: item.focus });
    }
  };
  for (const [topic, group] of record(plan.topics, 'seed plan topics')) addGroup(topic === 'basic-contracts' ? 'basic' : 'topic', topic, group);
  for (const [topic, group] of record(plan.compositions, 'seed plan compositions')) addGroup('composition', topic, group);
  assert.equal(records.size, plan.model.total, 'Seed plan total does not match its entries');
  const seeded = [...records.values()].filter(item => item.status === 'seeded').length;
  const planned = records.size - seeded;
  assert.equal(seeded, plan.model.seeded, 'Seed plan seeded count does not match its entries');
  assert.equal(planned, plan.model.planned, 'Seed plan planned count does not match its entries');
  for (const [id, metadata] of seedMetadata) {
    const plannedSeed = records.get(id);
    assert.ok(plannedSeed, 'Test seed is missing from the denominator plan: ' + id);
    assert.equal(plannedSeed.status, 'seeded', 'Test seed must be marked seeded: ' + id);
    assert.equal(plannedSeed.kind, metadata.kind, 'Seed kind differs between manifest and plan: ' + id);
    assert.equal(plannedSeed.topic, metadata.topic, 'Seed topic differs between manifest and plan: ' + id);
  }
  for (const [id, plannedSeed] of records) {
    if (plannedSeed.status === 'seeded') assert.ok(seeds.has(id), 'Seed plan says seeded but no test seed exists: ' + id);
  }
  return records;
}

export function loadCases(root, seeds, parseYaml = parseFixtureYaml) {
  seeds ??= loadSeeds(root, parseYaml);
  const seedMetadata = loadSeedManifest(root, seeds, parseYaml);
  const seedPlan = loadSeedPlan(root, seeds, seedMetadata, parseYaml);
  const { origins } = readYaml(root, seedDirectory + '/seed-origins.yaml', parseYaml);
  const catalog = readYaml(root, 'tests/e2e/catalog.yaml', parseYaml);
  assert.deepEqual(Object.keys(catalog).sort(), ['pending', 'seeds', 'version'], 'Unknown or missing test catalog section');
  assert.equal(catalog.version, 2, 'Unsupported test catalog version');
  const assigned = new Set();
  const fixtureTrees = new Map();
  const cases = [];
  for (const [seedId, binding] of record(catalog.seeds, 'test seeds')) {
    assert.ok(seeds.has(seedId), 'Unknown test seed: ' + seedId);
    register(assigned, seedId, 'seed assignment');
    const seedPath = seeds.get(seedId);
    const ownerPath = seeds.get(origins[seedId]?.seed ?? seedId);
    assert.ok(ownerPath?.startsWith('primary/'), 'CLI entry needs a seed tree leaf: ' + seedId);
    const document = posix.join(seedDirectory, ownerPath);
    const fixtures = posix.join(posix.dirname(document), 'cases');
    if (!fixtureTrees.has(fixtures)) fixtureTrees.set(fixtures, new Set());
    const entryDirectories = fixtureTrees.get(fixtures);
    const primary = seedPath.startsWith('primary/') ? posix.join(posix.dirname(document), 'original') : undefined;
    const primaryLocator = primary && readYaml(root, primary + '/case.yaml', parseYaml).entry;
    let primaryMatched = false;
    const runners = record(binding, 'CLI runners for ' + seedId);
    assert.ok(runners.length, 'No CLI runner for seed: ' + seedId);
    for (const [runner, entries] of runners) {
      const scene = frontendScenario(runner) ? runner : undefined;
      assert.ok(scene || runner === 'source' || runner === 'module', 'Unknown test runner: ' + runner);
      assert.ok(Array.isArray(entries) && entries.length, 'No test entry for seed: ' + seedId + ' / ' + runner);
      const language = runner === 'source' ? 'java' : 'typescript';
      const syntax = runner === 'module'
        ? /^[\w-]+\.ts#[\w$]+(?:\.[\w$]+)*$/
        : scene ? /^[\w$]+$/ : /^[\w$]+(?:[.#][\w$]+)*$/;
      const extension = language === 'java' ? '.java' : '.ts';
      const matchesLanguage = primaryLocator?.split('#')[0].endsWith(extension);
      const entryLocator = runner === 'module' ? primaryLocator?.replace(/^src\//, '') : primaryLocator?.split('#')[1];
      for (const entry of entries) {
        assert.match(entry, syntax, 'Invalid seed entry: ' + seedId + ' / ' + runner);
        const label = entry.replaceAll('#', '--');
        const entryDirectory = scene ? scene + '--' + label : label;
        const relative = posix.join(seedId, entryDirectory);
        const primaryEntry = matchesLanguage && entry === entryLocator;
        if (primaryEntry) {
          assert.ok(!primaryMatched, 'Ambiguous primary entry for ' + seedId);
          primaryMatched = true;
        }
        if (!primaryEntry || existsSync(join(root, fixtures, relative))) register(entryDirectories, relative, 'entry directory');
        cases.push({
          seedId, document, entry, language, scene, caseDirectory: fixtures + '/' + relative,
          primaryDirectory: primaryEntry ? primary : undefined,
          ...seedMetadata.get(seedId), planStatus: seedPlan.get(seedId).status,
        });
      }
    }
    assert.ok(!primary || primaryMatched, 'Primary entry missing from CLI catalog: ' + seedId);
  }

  assert.ok(cases.length, 'No registered CLI test entries');
  assert.ok(Array.isArray(catalog.pending), 'Expected a list of pending seeds');
  for (const id of catalog.pending) {
    assert.ok(seeds.has(id), 'Unknown pending seed: ' + id);
    register(assigned, id, 'seed assignment');
  }
  const registered = new Set(cases.map(item => item.seedId));
  for (const [id, plan] of seedPlan) {
    if (plan.status !== 'seeded') continue;
    const expected = registered.has(id) ? 'covered' : 'pending';
    assert.equal(plan.testStatus, expected, 'Seed plan test status disagrees with the CLI catalog: ' + id);
  }
  assert.deepEqual([...assigned].sort(), [...seeds.keys()].sort(), 'Every seed needs a test binding or an explicit pending status');
  const catalogRoots = inventory(root, seedDirectory, file => file.endsWith('/cases') && !file.includes('/cases/') && !file.includes('/src/'));
  for (const folder of catalogRoots) assert.ok(fixtureTrees.has(posix.join(seedDirectory, folder)), 'Unexpected fixture root: ' + folder);
  for (const [fixtures, entries] of fixtureTrees) validateFixtureTree(root, fixtures, entries);
  return cases;
}

// Before the entry level, the only allowed nodes are directories derived
// from registered seeds. The fixture loader checks everything below each entry.
function validateFixtureTree(root, fixtures, entryDirectories) {
  const branches = new Map();
  for (const directory of entryDirectories) {
    let parent = '';
    for (const part of directory.split('/')) {
      if (!branches.has(parent)) branches.set(parent, new Set());
      branches.get(parent).add(part);
      parent = posix.join(parent, part);
    }
  }

  for (const [parent, expected] of branches) {
    const directory = posix.join(fixtures, parent);
    const entries = readdirSync(join(root, directory), { withFileTypes: true });
    for (const entry of entries) {
      assert.ok(entry.isDirectory() && expected.has(entry.name),
        'Unexpected fixture path: ' + posix.join(directory, entry.name));
    }
    const present = new Set(entries.map(entry => entry.name));
    for (const part of expected) {
      assert.ok(present.has(part), 'Missing fixture directory: ' + posix.join(directory, part));
    }
  }
}
