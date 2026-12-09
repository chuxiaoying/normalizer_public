import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { extname, join, posix } from 'node:path';
import { expansionReference, loadCases, parseFixtureYaml, referencePrefix } from './catalog.mjs';
import { diagnosticCode } from './rejection.mjs';
import { cliCoverageModes } from './cli-coverage-profile.mjs';

import { frontendScenario } from '../../../implementation/tools/scenarios/registry.mjs';

const sourcePath = /^src\/(?:[\w$.-]+\/)*[\w$.-]+\.(?:java|ts)$/;

const caseName = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
const sourceDirectory = /^[\w$.-]+$/;

// Walk the project as checked in, keeping relative paths independent of the host OS.
function readSources(root, directory, relative = 'src') {
  return readdirSync(join(root, directory, relative), { withFileTypes: true }).flatMap(item => {
    const path = posix.join(relative, item.name);
    if (item.isDirectory()) {
      assert.match(item.name, sourceDirectory, directory + ': invalid source directory ' + path);
      return readSources(root, directory, path);
    }
    assert.ok(item.isFile() && sourcePath.test(path), directory + ': unexpected source file ' + path);
    return [[path, readFileSync(join(root, directory, path), 'utf8')]];
  });
}

// Maven parent descriptors are real project inputs, not source or test metadata.
function readParentPoms(root, directory, relative) {
  const files = readdirSync(join(root, directory, relative), { withFileTypes: true });
  assert.ok(files.length > 0, directory + ': empty Maven descriptor directory ' + relative);
  return files.flatMap(item => {
    const path = posix.join(relative, item.name);
    if (item.isDirectory() && caseName.test(item.name)) return readParentPoms(root, directory, path);
    assert.ok(item.isFile() && item.name === 'pom.xml', directory + ': unexpected Maven descriptor ' + path);
    return [path];
  });
}

function loadFixture(root, {directory: caseDirectory, document, primary}, inputs, parseYaml, allowMissingReferences) {
  const file = caseDirectory + '/case.yaml';
  const directory = caseDirectory + '/project';
  const children = readdirSync(join(root, directory), { withFileTypes: true });
  const fixture = parseYaml(readFileSync(join(root, file), 'utf8'));
  const { intent, reject, profile, projectRoot } = fixture;
  const sources = readSources(root, directory).sort(([left], [right]) => left.localeCompare(right));
  const input = Object.fromEntries(sources);
  const declared = Object.hasOwn(fixture, 'entry') ? fixture.entry : fixture.expected?.entry?.function;
  let locator = declared;
  if (locator === undefined) {
    const defaults = ['src/Main.java#Main.run', 'src/main.ts#run']
      .filter(entry => Object.hasOwn(input, entry.split('#')[0]));
    assert.equal(defaults.length, 1, file + ': provide an entry or exactly one conventional entry file');
    locator = defaults[0];
  }
  assert.equal(typeof locator, 'string', file + ': expected a CLI entry string');
  const runner = Object.hasOwn(fixture, 'runner') ? fixture.runner :
    ({'.java':'source', '.ts':'module'})[extname(locator.split('#')[0])];
  const scene = frontendScenario(runner) ? runner : undefined;
  assert.ok(scene || runner === 'source' || runner === 'module', file + ': unknown runner');
  assert.ok(declared !== undefined || !scene, file + ': a frontend scenario requires an explicit locator');
  const expected = fixture.expected;
  if (expected) {
    assert.equal(expected.schema, 'normalizer.pers/1', file + ': expected PERS must use the current design version');
  }
  if (expected && declared === undefined) {
    assert.ok(expected.entry && typeof expected.entry === 'object' && !Array.isArray(expected.entry), file + ': missing expected entry');
    expected.entry = {function:locator, ...expected.entry};
  }
  const language = runner === 'source' ? 'java' : 'typescript';
  const rootManifests = children.filter(item => item.isFile() && (['package.json', 'pom.xml'].includes(item.name)
      || language === 'typescript' && item.name === 'tsconfig.json'))
    .map(item => item.name);
  const hasMaven = language === 'java' && rootManifests.includes('pom.xml');
  const mavenDirectories = children.filter(item => item.name !== 'src' && hasMaven &&
    item.isDirectory() && caseName.test(item.name));
  assert.ok(children.length === 1 + rootManifests.length + mavenDirectories.length &&
    children.some(item => item.name === 'src' && item.isDirectory()),
    directory + ': expected src and optional input manifests');
  const manifests = rootManifests.concat(mavenDirectories.flatMap(item =>
    readParentPoms(root, directory, item.name))).sort();
  assert.ok(Object.hasOwn(fixture, 'intent'), file + ': missing required intent');
  assert.ok(typeof intent === 'string' && intent.trim(), file + ': intent must be a nonempty string');
  if (document && !primary && (!allowMissingReferences || referencePrefix.test(intent))) {
    const references = [...intent.matchAll(expansionReference)];
    const scenario = intent.replace(expansionReference, '');
    assert.ok(references.length && !referencePrefix.test(scenario) && /[\p{L}\p{N}]/u.test(scenario),
      file + ': intent needs a scenario and well-formed expansion references');
    const {expand} = parseYaml(readFileSync(join(root, document), 'utf8'));
    for (const [, id] of references) {
      assert.ok(expand.some(rule => rule.id === id), file + ': unknown expansion anchor ' + id + ' in this seed');
    }
  }
  assert.notEqual(Object.hasOwn(fixture, 'expected'), Object.hasOwn(fixture, 'reject'),
    file + ': declare exactly one outcome');
  const keys = ['intent', reject ? 'reject' : 'expected'];
  if (Object.hasOwn(fixture, 'entry')) {
    assert.ok(reject, file + ': put the successful locator in expected.entry.function');
    keys.push('entry');
  }
  if (Object.hasOwn(fixture, 'runner')) keys.push('runner');
  for (const field of ['source', 'preprocessing', 'notes']) {
    if (!Object.hasOwn(fixture, field)) continue;
    assert.ok(primary && typeof fixture[field] === 'string' && fixture[field].trim(), file + ': invalid main case material ' + field);
    keys.push(field);
  }
  if (primary) assert.ok(fixture.source, file + ': missing original source');
  if (Object.hasOwn(fixture, 'profile') && cliCoverageModes.has(profile)) {
    const typed = ['cli-carrier-size-limit', 'cli-controlled-kernel-transport', 'cli-linked-module-budget', 'cli-ts-entry-symlink-non-ts', 'cli-scenario-bad-locator', 'cli-ts-linked-source-alias', 'cli-ts-linked-source-non-ts', 'cli-ts-linked-source-outside', 'cli-scenario-entry-symlink-non-ts'].includes(profile);
    const inputLanguage = typed ? 'typescript' : 'java';
    assert.ok(language === inputLanguage && Boolean(scene) === (['cli-scenario-bad-locator', 'cli-scenario-entry-symlink-non-ts'].includes(profile)) && Boolean(reject) === (profile === 'cli-json-diagnostic'),
      file + ': invalid official CLI profile shape');
    keys.push('profile');
  } else if (Object.hasOwn(fixture, 'profile')) {
    assert.ok(language === 'java' && !scene && Boolean(reject) === (profile === 'diagnostic-debug'),
      file + ': diagnostic-debug requires a Java rejection; other profiles require a successful Java source case');
    assert.ok(['diagnostic-debug', 'kernel-input-prepare', 'kernel-node-path', 'kernel-node-receipt-paths', 'kernel-node-choice-paths', 'kernel-node-identity-paths', 'math-normalize', 'math-relation', 'math-cache-eviction', 'math-affine-budget', 'math-casewhen-group', 'math-coverage-proof', 'math-coverage-input-size', 'math-proof-budget', 'math-proof-input-size', 'math-proof-at-input-limit', 'math-path-proof', 'manifest-directory-unreadable', 'math-budget-config', 'math-step-exhaustion', 'math-nested-step-exhaustion', 'math-candidate-exhaustion', 'math-candidate-fallback', 'math-profile-sink', 'math-let-budget', 'kernel-stderr-event-budget', 'kernel-control-path'].includes(profile), file + ': unsupported profile contract');
    keys.push('profile');
  }
  if (Object.hasOwn(fixture, 'nodePaths')) {
    assert.equal(profile, 'kernel-node-path', file + ': nodePaths requires kernel-node-path');
    assert.ok(Array.isArray(fixture.nodePaths) && fixture.nodePaths.length > 0 &&
      fixture.nodePaths.every(path => typeof path === 'string' && path.trim()), file + ': expected node paths');
    keys.push('nodePaths');
  }
  if (Object.hasOwn(fixture, 'capacityDetail')) {
    assert.ok(expected && !profile && typeof fixture.capacityDetail === 'string'
      && /^[A-Za-z][A-Za-z0-9_. -]+ [A-Za-z0-9_. -]+$/.test(fixture.capacityDetail),
      file + ': a capacity case requires a complete PERS and a specific diagnostic detail');
    if (fixture.capacityDetail === 'normalization candidate_nodes budget exhausted') {
      assert.ok(Object.hasOwn(fixture, 'candidateBudget'), file + ': specify the candidate node limit');
    }
    keys.push('capacityDetail');
  }
  if (Object.hasOwn(fixture, 'candidateBudget')) {
    assert.ok(['math-candidate-exhaustion', 'math-candidate-fallback'].includes(profile) ||
      fixture.capacityDetail === 'normalization candidate_nodes budget exhausted',
      file + ': candidateBudget requires a candidate budget check');
    assert.ok(Number.isSafeInteger(fixture.candidateBudget) && fixture.candidateBudget >= 0,
      file + ': candidateBudget must be a nonnegative integer');
    keys.push('candidateBudget');
  }
  if (Object.hasOwn(fixture, 'projectRoot')) {
    assert.ok(reject && !scene, file + ': project root variant requires a standalone entry rejection');
    if (projectRoot === 'module-only') {
      assert.ok(language === 'java' && hasMaven && manifests.includes('parent/pom.xml'),
        file + ': module-only requires a Java Maven module and sibling parent descriptor');
    } else {
      assert.equal(projectRoot, 'entry-file', file + ': unsupported project root variant');
    }
    keys.push('projectRoot');
  }
  assert.deepEqual(Object.keys(fixture).sort(), keys.sort(), file);
  const [main, symbol, extra] = locator.split('#');
  const tsInvocation = /^[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*$/;
  const extension = language === 'typescript' ? '.ts' : '.java';
  const canonical = Boolean(symbol && extra === undefined && sourcePath.test(main) && posix.normalize(main) === main
    && main.endsWith(extension) && (language !== 'typescript' || tsInvocation.test(symbol)));
  // Negative source cases send the exact invalid argument to the CLI.
  // Keep normal locators and scenario fixtures on the positive convention.
  const malformedSource = !canonical && !scene && Boolean(reject);
  assert.ok(canonical || malformedSource, file + ': invalid CLI entry locator');
  if (projectRoot) assert.ok(canonical, file + ': project root variant requires a valid source locator');
  if (malformedSource) {
    const hasSource = sources.some(([path]) => path.endsWith(extension));
    assert.ok(!locator.includes('\0') && reject.fragments?.length > 1 && hasSource,
      file + ': malformed locator rejection needs an ordinary source and a precise diagnostic');
  } else {
    assert.ok(Object.hasOwn(input, main), file + ': the entry source must be in the fixture');
  }
  if (reject) {
    assert.ok(Object.keys(reject).every(key => ['fragments', 'kind', 'location'].includes(key)), file);
    assert.ok(Array.isArray(reject.fragments) && reject.fragments.every(text => typeof text === 'string' && text.trim()) &&
      diagnosticCode(reject.fragments[0]), file + ': rejection must name a primary diagnostic');
    if (reject.kind !== undefined) assert.match(reject.kind, /^[A-Z_]+$/, file);
    if (reject.location !== undefined) assert.match(reject.location, sourcePath, file);
  } else {
    assert.equal(expected?.entry?.function, locator, file + ': the complete PERS must name this entry');
  }

  const manifestFiles = manifests.map(name => [name, readFileSync(join(root, directory, name), 'utf8')]);
  const key = JSON.stringify([language, scene ?? null, projectRoot ?? null, locator, sources, manifestFiles]);
  assert.ok(!inputs.has(key), 'Duplicate CLI input: ' + inputs.get(key) + ' and ' + file);
  inputs.set(key, file);
  return {language, scene, fixture:{file, directory, input, manifests, ...fixture, runner, entry:locator}};
}

function* cliContractDirectories(root) {
  const folder = 'tests/e2e/cli-contracts';
  for (const dir of readdirSync(join(root, folder), {withFileTypes:true}).sort((a, b) => a.name.localeCompare(b.name))) {
    assert.ok(dir.isDirectory() && (cliCoverageModes.has(dir.name) || dir.name === 'math-budget-config'),
      'Unknown CLI contract: ' + dir.name);
    yield {name:dir.name, directory:folder + '/' + dir.name};
  }
}

export function* loadFixtureEntries(root, {seeds, parseYaml = parseFixtureYaml, includeCliContracts = false, allowMissingReferences = false} = {}) {
  const inputs = new Map();
  const registrations = loadCases(root, seeds, parseYaml);
  if (includeCliContracts) registrations.push(...cliContractDirectories(root));
  for (const registration of registrations) {
    const {language, scene, fixture} = loadFixture(root, registration, inputs, parseYaml, allowMissingReferences);
    if (!registration.document) {
      assert.equal(fixture.profile, registration.name, fixture.file + ': expected the registered CLI contract profile');
      assert.ok(!referencePrefix.test(fixture.intent), fixture.file + ': unexpected seed reference in CLI contract');
    }
    yield {...registration, language, scene, cases:[{name:registration.name, ...fixture}]};
  }
}
