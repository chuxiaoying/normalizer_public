import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { assertProfile, withoutProfile } from './harness/profile.mjs';
import { cpSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { loadFixtureEntries } from './harness/fixtures.mjs';
import { loadJavaSyntaxCoverage } from './harness/java-syntax-coverage.mjs';
import { assertPers } from './harness/pers-schema.mjs';
import { assertCapacity, assertRejection } from './harness/rejection.mjs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import YAML from '../../implementation/tools/frontend/node_modules/yaml/dist/index.js';

const root = fileURLToPath(new URL('../../', import.meta.url));

const entries = [...loadFixtureEntries(root)];
loadJavaSyntaxCoverage(root, entries);

for (const { seedId, entry, scene, language, cases } of entries) {
  for (const fixture of cases) {
    test([seedId, entry, fixture.name].join(' / '), t => {
      const project = mkdtempSync(join(tmpdir(), 'normalizer-example-'));
      t.after(() => rmSync(project, { recursive: true, force: true }));
      const submittedRoot = fixture.projectRoot === 'module-only' ? join(project, 'module') : project;
      mkdirSync(submittedRoot, { recursive: true });
      cpSync(join(root, fixture.directory, 'src'), join(submittedRoot, 'src'), { recursive: true });
      for (const name of fixture.manifests) {
        const destination = join(fixture.projectRoot === 'module-only' && name === 'parent/pom.xml' ? project : submittedRoot, name);
        mkdirSync(dirname(destination), { recursive: true });
        cpSync(join(root, fixture.directory, name), destination);
      }
      const locator = fixture.entry;
      const inputRoot = fixture.projectRoot === 'entry-file' ? join(submittedRoot, locator.split('#')[0]) : submittedRoot;
      const args = scene ? ['scenario', scene, inputRoot, '--entry', locator]
        : language === 'typescript' ? ['module', inputRoot, '--entry', locator]
        : ['source', inputRoot, locator];
      const env = fixture.profile ? withoutProfile(process.env) : process.env;
      const capacity = fixture.capacityDetail;
      if (fixture.expected) assertPers(fixture.expected, fixture.file + ' expected');
      const run = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
        cwd: root, encoding: 'utf8', timeout: 120_000,
        maxBuffer: Math.max(1024 * 1024, 2 * Buffer.byteLength(JSON.stringify(fixture.expected ?? {}))),
        env: capacity && fixture.candidateBudget !== undefined
          ? { ...env, NORMALIZER_MATH_MAX_CANDIDATE_NODES: String(fixture.candidateBudget) } : env,
      });
      if (run.error) throw run.error;
      assert.equal(run.signal, null, fixture.file + ': CLI terminated by signal');
      if (fixture.reject) {
        const { fragments, kind, location } = fixture.reject;
        if (fixture.profile) {
          assertProfile(fixture.profile, { root, args, file: fixture.file, locator, rejection: fixture.reject });
        }
        assertRejection(run, locator, fragments, kind, location);
      } else if (capacity && run.status !== 0) {
        assertCapacity(run, locator, capacity);
      } else {
        assert.equal(run.status, 0, run.stderr.trim() || 'Normalizer failed without a diagnostic');
        const actual = YAML.parse(run.stdout);
        assertPers(actual, fixture.file + ' actual');
        assert.deepEqual(actual, fixture.expected);
        if (fixture.profile) assertProfile(fixture.profile, { root, args, run, file: fixture.file, nodePaths: fixture.nodePaths, candidateBudget: fixture.candidateBudget, t });
      }
    });
  }
}
