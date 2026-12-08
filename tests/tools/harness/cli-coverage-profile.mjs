import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { appendFileSync, chmodSync, closeSync, copyFileSync, mkdirSync, mkdtempSync, openSync, readdirSync, renameSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { assertRejection, diagnosticCode } from './rejection.mjs';
import { assertCliTransportProbe } from './cli-transport-probe.mjs';

export const cliCoverageModes = new Set([
  'cli-errors-catalog', 'cli-json-diagnostic', 'cli-nonutf8-argument', 'cli-result-transport',
  'cli-carrier-size-limit', 'cli-source-symlink-dir', 'cli-source-symlink-outside',
  'cli-source-symlink-alias', 'cli-source-nonutf8-name', 'cli-source-empty',
  'cli-source-fifo', 'cli-source-unreadable-directory',
  'cli-ts-linked-source-alias', 'cli-ts-linked-source-non-ts', 'cli-ts-linked-source-outside', 'cli-scenario-entry-symlink-non-ts',
  'cli-controlled-kernel-transport', 'cli-linked-module-budget', 'cli-ts-entry-symlink-non-ts', 'cli-scenario-bad-locator',
]);

export function assertCliCoverageProfile(mode, input, baseEnv) {
  if (!cliCoverageModes.has(mode)) return false;
  const {root, args, file, rejection, t} = input;
  const command = join(root, 'implementation/tools/normalizer');
  const options = {cwd: root, encoding: 'utf8', timeout: 120_000, env: baseEnv};
  const run = (argv, overrides = {}) => {
    const result = spawnSync(command, argv, {...options, ...overrides});
    if (result.error) throw result.error;
    assert.equal(result.signal, null, file + ': expected the CLI to complete with a structured result');
    return result;
  };
  if (mode === 'cli-controlled-kernel-transport') {
    assertCliTransportProbe(input, baseEnv);
    return true;
  }
  if (mode === 'cli-errors-catalog') {
    const result = run(['errors']);
    assert.equal(result.status, 0);
    assert.equal(result.stderr, '');
    assert.match(result.stdout, /\|.*错误|\|.*诊断/);
    for (const code of ['NORM-USAGE', 'NORM-RESULT-TRANSPORT', 'NORM-ENGINE-FAILURE']) {
      const rows = result.stdout.split('\n').filter(line => line.startsWith('| `' + code + '` |'));
      assert.equal(rows.length, 1, file + ': expected one real catalog row for ' + code);
      assert.equal(rows[0].split('|').length, 8, file + ': catalog row must expose all six documented fields');
    }
    return true;
  }
  if (mode === 'cli-json-diagnostic') {
    const result = run(['--diagnostic-format=json', ...args], {env: {...baseEnv, NORMALIZER_DIAGNOSTIC_DEBUG: '1'}});
    assert.equal(result.status, 1);
    assert.equal(result.stdout, '');
    const diagnostic = JSON.parse(result.stderr);
    assert.equal(diagnostic.schema, 'normalizer.diagnostic/1');
    assert.equal(diagnostic.code, diagnosticCode(rejection.fragments[0]));
    assert.equal(diagnostic.result, 'not-produced');
    if (diagnostic.code === 'NORM-OUT-OF-SOURCE') {
      assert.equal(diagnostic.panic_kind, 'NOT_SUPPORT');
      assert.match(diagnostic.implementation_location, /:[0-9]+:[0-9]+$/);
    }
    for (const field of ['kind', 'stage', 'summary', 'action', 'design']) {
      assert.equal(typeof diagnostic[field], 'string');
      assert.ok(diagnostic[field].trim(), file + ': empty diagnostic ' + field);
    }
    assert.ok(Array.isArray(diagnostic.details) && diagnostic.details.every(detail => typeof detail === 'string'));
    if (rejection.kind) assert.equal(diagnostic.kind, rejection.kind);
    return true;
  }
  if (mode === 'cli-nonutf8-argument') {
    if (process.platform !== 'linux') {
      t.diagnostic('A non-UTF-8 argument is a Linux host condition');
      return true;
    }
    const raw = String.raw`exec "$1" source "$2" "$(printf '%s\377' "$3")"`;
    for (const debug of [false, true]) {
      const result = spawnSync('bash', ['-c', raw, 'coverage-source', command, args[1], args[2]], {
        ...options, env: {...baseEnv, ...(debug ? {NORMALIZER_DIAGNOSTIC_DEBUG: '1'} : {})},
      });
      if (result.error) throw result.error;
      assert.equal(result.signal, null);
      assertRejection(result, file, ['[NORM-ENGINE-FAILURE]', 'kind=ENGINE_FAILURE', 'stage=internal']);
      const implementationLocation = /^implementation_location=.+:[0-9]+:[0-9]+$/m;
      if (debug) assert.match(result.stderr, implementationLocation);
      else assert.doesNotMatch(result.stderr, implementationLocation);
      assert.doesNotMatch(result.stderr, /^thread '.+'(?: \(\d+\))? panicked at /m);
    }
    return true;
  }
  if (mode === 'cli-result-transport') {
    if (process.platform !== 'linux') {
      t.diagnostic('A full device is a Linux host condition');
      return true;
    }
    const fd = openSync('/dev/full', 'w');
    try {
      const result = run(args, {stdio: ['ignore', fd, 'pipe']});
      assertRejection({...result, stdout: ''}, file,
        ['[NORM-RESULT-TRANSPORT]', 'kind=ENVIRONMENT', 'stage=transport', 'unable to write PERS']);
    } finally {
      closeSync(fd);
    }
    return true;
  }
  if (mode === 'cli-carrier-size-limit') {
    const source = join(args[1], args[3].split('#')[0]);
    appendFileSync(source, '\n/*' + ' '.repeat(32 * 1024 * 1024) + '*/\n');
    const result = run(args);
    assertRejection(result, file, ['[NORM-ANALYSIS-INCOMPLETE]', 'panic_kind=CAPACITY']);
    return true;
  }
  if (mode === 'cli-linked-module-budget') {
    const source = join(args[1], args[3].split('#')[0]);
    for (let i = 0; i < 130; i++) {
      const child = join(args[1], 'src', 'segment-' + i + '.ts');
      const edge = i + 1 < 130
        ? 'import { step as next } from "./segment-' + (i + 1) + '.ts";\n'
        : '';
      writeFileSync(child, edge + 'export function step(value: number): number { return '
        + (edge ? 'next(value)' : 'value') + '; }\n');
    }
    appendFileSync(source, '\nimport { step } from "./segment-0.ts";\n');
    assertRejection(run(args), file, ['[NORM-ANALYSIS-INCOMPLETE]', 'panic_kind=CAPACITY', 'project module graph budget']);
    return true;
  }
  if (mode === 'cli-ts-entry-symlink-non-ts') {
    const source = join(args[1], args[3].split('#')[0]);
    const outsideExtension = source + '.txt';
    renameSync(source, outsideExtension);
    symlinkSync(outsideExtension, source);
    assertRejection(run(args), file, ['[NORM-TS-MODULE]', 'executable .ts source file']);
    return true;
  }
  if (mode === 'cli-ts-linked-source-alias') {
    const other = join(args[1], 'src', 'other.ts');
    rmSync(other);
    symlinkSync('helper.ts', other);
    assertRejection(run(args), file, ['[NORM-TS-MODULE]', 'ambiguous project module alias: src/other.ts']);
    return true;
  }
  if (mode === 'cli-ts-linked-source-non-ts') {
    const helper = join(args[1], 'src', 'helper.ts');
    renameSync(helper, helper + '.txt');
    symlinkSync('helper.ts.txt', helper);
    assertRejection(run(args), file, ['[NORM-TS-MODULE]', 'relative import must resolve to an executable .ts source']);
    return true;
  }
  if (mode === 'cli-ts-linked-source-outside') {
    const external = mkdtempSync(join(tmpdir(), 'normalizer-linked-source-'));
    t.after(() => rmSync(external, {recursive: true, force: true}));
    const helper = join(args[1], 'src', 'helper.ts');
    const externalHelper = join(external, 'helper.ts');
    copyFileSync(helper, externalHelper);
    rmSync(helper);
    symlinkSync(externalHelper, helper);
    assertRejection(run(args), file, ['[NORM-TS-MODULE]', '[SOURCE-OUTSIDE-ROOT]', 'src/helper.ts resolves outside the selected source directory']);
    return true;
  }
  if (mode === 'cli-scenario-entry-symlink-non-ts') {
    const source = join(args[2], args[4].split('#')[0]);
    renameSync(source, source + '.txt');
    symlinkSync(source + '.txt', source);
    assertRejection(run(args), file, ['[NORM-SCENARIO-INPUT]', 'scenario entry must resolve to an executable .ts file']);
    return true;
  }
  if (mode === 'cli-scenario-bad-locator') {
    assertRejection(run([...args.slice(0, -1), args.at(-1) + '#duplicate']), file,
      ['[NORM-SCENARIO-INPUT]']);
    return true;
  }
  const project = args[1];
  const source = join(project, args[2].split('#')[0]);
  let code;
  switch (mode) {
    case 'cli-source-symlink-dir':
      symlinkSync(join(project, 'src'), join(project, 'linked-sources'), 'dir');
      code = 'SOURCE-SYMLINK-DIRECTORY';
      break;
    case 'cli-source-symlink-outside': {
      const other = mkdtempSync(join(tmpdir(), 'normalizer-external-source-'));
      t.after(() => rmSync(other, {recursive: true, force: true}));
      const outside = join(other, 'Outside.java');
      writeFileSync(outside, 'class Outside {}\n');
      symlinkSync(outside, join(project, 'src', 'Outside.java'));
      code = 'SOURCE-OUTSIDE-ROOT';
      break;
    }
    case 'cli-source-symlink-alias':
      symlinkSync(source, join(project, 'src', 'Alias.java'));
      code = 'SOURCE-ALIAS';
      break;
    case 'cli-source-nonutf8-name':
      if (process.platform !== 'linux') {
        t.diagnostic('A non-UTF-8 filename is a Linux host condition');
        return true;
      }
      {
        const invalidName = Buffer.concat([Buffer.from(join(project, 'src', 'case-')), Buffer.from([255]), Buffer.from('.java')]);
        writeFileSync(invalidName, 'class Bad {}\n');
        try {
          assertRejection(run(args), file, ['[SOURCE-PATH-FAILED]']);
        } finally {
          rmSync(invalidName, {force: true});
        }
      }
      return true;
    case 'cli-source-empty':
      rmSync(source);
      code = 'SOURCE-EMPTY';
      break;
    case 'cli-source-fifo': {
      const fifo = spawnSync('mkfifo', [join(project, 'src', 'NamedPipe.java')], options);
      if (fifo.error) throw fifo.error;
      assert.equal(fifo.status, 0);
      code = 'SOURCE-READ-FAILED';
      break;
    }
    case 'cli-source-unreadable-directory': {
      const child = join(project, 'src', 'sealed');
      mkdirSync(child);
      chmodSync(child, 0);
      try {
        try {
          readdirSync(child);
          t.diagnostic('Directory-permission contrast requires an unprivileged POSIX account');
          return true;
        } catch (error) {
          if (!['EACCES', 'EPERM'].includes(error.code)) throw error;
        }
        assertRejection(run(args), file, [
          '[NORM-INPUT-MANIFEST]', 'kind=INPUT', 'stage=manifest', 'sealed',
        ]);
      } finally {
        chmodSync(child, 0o700);
      }
      return true;
    }
  }
  assertRejection(run(args), file, ['[' + code + ']']);
  return true;
}
