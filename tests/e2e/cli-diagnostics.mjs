import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { closeSync, openSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));

export const diagnosticCases = [];
function test(name, options, run) {
  const applicable = typeof options === 'function' || !options.skip;
  diagnosticCases.push({
    title: 'CLI diagnostics / ' + name,
    file: 'tests/e2e/cli-diagnostics.mjs',
    language: 'CLI',
    intended: '诊断或命令合同',
    applicable,
    run: run ?? options,
  });
}


function run(args, env = {}, stdio) {
  const result = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
    cwd: root, env: { ...process.env, ...env }, encoding: 'utf8',
    stdio, timeout: 120_000, maxBuffer: 4 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  assert.equal(result.signal, null);
  return result;
}

function project(t, files) {
  const path = mkdtempSync(join(tmpdir(), 'normalizer-cli-contract-'));
  t.after(() => rmSync(path, { recursive: true, force: true }));
  mkdirSync(join(path, 'src'));
  for (const [file, text] of Object.entries(files)) writeFileSync(join(path, 'src', file), text);
  return path;
}

function failure(result, code, kind, exit = 1) {
  assert.equal(result.status, exit, result.stderr);
  assert.equal(result.stdout, '');
  const diagnostic = JSON.parse(result.stderr);
  assert.equal(diagnostic.schema, 'normalizer.diagnostic/1');
  assert.equal(diagnostic.code, code);
  assert.equal(diagnostic.kind, kind);
  assert.equal(diagnostic.result, 'not-produced');
  return diagnostic;
}

const json = '--diagnostic-format=json';

test('dispatch failures are structured and preserve quotes and control characters', () => {
  const command = 'unknown "command" \\foo\nbar\t';
  const diagnostic = failure(run([json, command]), 'NORM-USAGE', 'USAGE', 2);
  assert.deepEqual(diagnostic.details, ['unknown command: ' + command]);
});

test('a manifest on a new detail line retains its relative path', {skip: process.platform === 'win32'}, t => {
  const path = project(t, {'HelloWorld.java': helloSource});
  const folder = join(path, '\nreceipts');
  mkdirSync(folder);
  writeFileSync(join(folder, 'package.json'), JSON.stringify({dependencies: {receipt: '1'}}));
  const diagnostic = failure(run([json, 'source', path, 'src/HelloWorld.java#HelloWorld.addOne']),
    'NORM-INPUT-MANIFEST', 'INPUT');
  assert.equal(diagnostic.stage, 'manifest');
  assert.ok(diagnostic.details.every(detail => detail.trim().length > 0));
  assert.ok(diagnostic.details.some(detail => detail.includes('receipts/package.json')
    && detail.includes('dependencies.receipt')));
});

test('bootstrap failures are structured before the kernel can start', t => {
  const path = project(t, {});
  failure(run([json, 'source', path, 'src/Entry.java#Entry.run'], {
    TMPDIR: join(path, 'missing'),
  }), 'NORM-BOOTSTRAP-IO', 'ENVIRONMENT');
});

test('a Java business throw succeeds, unlike a reachable call without source', t => {
  const path = project(t, { 'Entry.java': `class Entry {
    static int businessFailure() { throw new IllegalArgumentException(); }
    static native int read();
    static int blocked(boolean readIt) { if (readIt) return read(); return 7; }
    static int unblocked() { if (false) return read(); return 7; }
  }` });
  const command = name => run([json, 'source', path, 'src/Entry.java#Entry.' + name]);
  const business = command('businessFailure');
  assert.equal(business.status, 0, business.stderr);
  assert.match(business.stdout, /throws:[\s\S]*IllegalArgumentException/);
  assert.doesNotMatch(business.stdout, /^R:/m);
  const blocked = failure(command('blocked'), 'NORM-OUT-OF-SOURCE', 'ABORT');
  assert.equal(blocked.panic_kind, 'NOT_SUPPORT');
  assert.match(blocked.location, /Entry\.blocked/);
  assert.equal(blocked.target, 'Entry.read');
  assert.match(blocked.details.join('\n'), /Panic: not-support/);
  assert.doesNotMatch(blocked.details.join('\n'), /ENGINE-FAILURE|panicked at/);
  const unblocked = command('unblocked');
  assert.equal(unblocked.status, 0, unblocked.stderr);
  assert.match(unblocked.stdout, /^R: '7'$/m);
});

test('TypeScript unavailable calls keep both arms in IR and abort only when reached', t => {
  const path = project(t, { 'Entry.ts': `export function reached(source: { read: () => number }, take: boolean): number {
    return take ? source.read() : 7;
  }
  export function dead(text: string): string {
    return false ? text.trim() : text;
  }` });
  const command = name => {
    const profile = join(path, name + '.profile');
    const result = run([json, 'module', path, '--entry', 'src/Entry.ts#' + name], {
      NORMALIZER_PROFILE_LOG: profile, NORMALIZER_DEBUG_CATEGORIES: 'kernel_execution.stage,kernel_execution.node',
    });
    return {result, profile: readFileSync(profile, 'utf8')};
  };
  const reached = command('reached');
  const diagnostic = failure(reached.result, 'NORM-OUT-OF-SOURCE', 'ABORT');
  assert.equal(diagnostic.panic_kind, 'NOT_SUPPORT');
  assert.equal(diagnostic.stage, 'execution');
  assert.equal(diagnostic.target, 'source.read');
  assert.match(reached.profile, /status=begin_entry_execute/);
  assert.match(reached.profile, /node=UnavailableCall/);
  assert.doesNotMatch(reached.profile, /status=completed_entry_execute/);
  const dead = command('dead');
  assert.equal(dead.result.status, 0, dead.result.stderr);
  assert.match(dead.result.stdout, /^R: text$/m);
  assert.match(dead.profile, /node=If [^\n]*UnavailableCall/);
  assert.doesNotMatch(dead.profile, /node=UnavailableCall/);
  assert.match(dead.profile, /status=completed_entry_execute/);
});

test('Java loop completion is decided by the engine, not by inspecting source branches', t => {
  const path = project(t, { 'Entry.java': `class Entry {
    static int run(int limit) {
        int total = 0;
        for (int i = 0; i < limit; i++) {
            if (i < 0) break;
            total = total + i;
        }
        return total;
    }
  }` });
  const profile = join(path, 'loop.profile');
  const diagnostic = failure(run([json, 'source', path, 'src/Entry.java#Entry.run'], {
    NORMALIZER_PROFILE_LOG: profile, NORMALIZER_DEBUG_CATEGORIES: 'kernel_execution.stage',
  }), 'NORM-LOOP', 'PREPROCESS_REQUIRED');
  assert.equal(diagnostic.stage, 'execution');
  const trace = readFileSync(profile, 'utf8');
  assert.match(trace, /status=begin_entry_execute/);
  assert.doesNotMatch(trace, /status=completed_entry_execute/);
});

test('a missing TypeScript file reports a typed location', t => {
  const path = project(t, {});
  const diagnostic = failure(run([json, 'module', path, '--entry', 'src/missing.ts#run']),
    'NORM-INPUT-IO', 'INPUT');
  assert.match(diagnostic.location, /src[/\\]missing\.ts$/);
});

test('TypeScript parser and checker evidence receive admission codes and positions', t => {
  const path = project(t, {
    'syntax.ts': 'export function run(: number { return 1; }',
    'type.ts': 'export function run(): number { return "text"; }',
    'host.ts': 'export function run(): string { return document.title; }',
  });
  const command = file => run([json, 'module', path, '--entry', 'src/' + file + '.ts#run']);
  const syntax = failure(command('syntax'), 'NORM-TS-SYNTAX', 'PREPROCESS_REQUIRED');
  assert.equal(syntax.stage, 'admission');
  assert.match(syntax.location, /syntax\.ts:1:[0-9]+$/);
  assert.match(syntax.tool_code, /^TS[0-9]+$/);
  const type = failure(command('type'), 'NORM-TS-TYPECHECK', 'PREPROCESS_REQUIRED');
  assert.equal(type.tool_code, 'TS2322');
  assert.match(type.details.join('\n'), /not assignable/);
  const host = failure(command('host'), 'NORM-TS-TYPECHECK', 'PREPROCESS_REQUIRED');
  assert.equal(host.tool_code, 'TS2584');
  assert.match(host.details.join('\n'), /Host libraries are not loaded/);
  assert.doesNotMatch(host.details.join('\n'), /include ['"]dom/);
});

test('explicit, implicit and resolved TypeScript any stop before execution', t => {
  const path = project(t, {
    'explicit.ts': 'function helper(value: any) { return value; } export function run(): number { return 1; }',
    'implicit.ts': 'function helper(value) { return value; } export function run(): number { return 1; }',
    'resolved.ts': 'function helper() { return JSON.parse("1"); } export function run(): number { return 1; }',
  });
  for (const [file, tool] of [['explicit', undefined], ['implicit', 'TS7006'], ['resolved', undefined]]) {
    const result = run([json, 'module', path, '--entry', 'src/' + file + '.ts#run']);
    const diagnostic = failure(result, 'NORM-TS-ANY', 'PREPROCESS_REQUIRED');
    assert.equal(diagnostic.panic_kind, 'NOT_SUPPORT');
    assert.equal(diagnostic.stage, 'admission');
    assert.equal(diagnostic.tool_code, tool);
    assert.match(diagnostic.details.join('\n'), new RegExp('Panic: not-support;.*' + file));
  }
});

test('a TypeScript scenario rejects compiler suppression in preflight', t => {
  const path = project(t, {
    'page.ts': '// @ts-nocheck\n/** @N componentProp Card#total.title */\nexport function run(): string { return "Title"; }',
  });
  const result = run([json, 'scenario', 'frontend-vo-consumption', path, '--entry', 'src/page.ts#run']);
  const diagnostic = failure(result, 'NORM-TS-CHECK-DIRECTIVE', 'PREPROCESS_REQUIRED');
  assert.match(diagnostic.location, /page\.ts:1:1$/);
  assert.match(diagnostic.details.join('\n'), /cannot disable or suppress/);
});

test('large TypeScript PERS is not limited by Node child-process buffering', t => {
  const literal = 'a'.repeat(1024 * 1024 + 32768);
  const path = project(t, { 'main.ts': 'export function run(): string { return "' + literal + '"; }' });
  const result = run(['module', path, '--entry', 'src/main.ts#run']);
  assert.equal(result.status, 0, result.stderr);
  assert.ok(result.stdout.includes(literal), 'the full string must be present, not just a prefix');
});

test('checked-in error documentation matches the live CLI catalog', () => {
  const result = run(['errors']);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, readFileSync(join(root, 'implementation/docs/cli-error-codes.md'), 'utf8'));
});

// Derive each filesystem input from the HelloWorld.addOne source fixture.
const helloFixture = join(root, 'tests/seeds/primary/kernel/fundamentals/expression-evaluation/original');
const helloSource = readFileSync(join(helloFixture, 'src/HelloWorld.java'));
const javaInputs = [
  ['empty source tree', 'SOURCE-EMPTY', 'no Java sources', path => rmSync(join(path, 'src/HelloWorld.java'))],
  ['invalid source bytes', 'SOURCE-DECODE-FAILED', 'Extra.java', path =>
    writeFileSync(join(path, 'src/Extra.java'), Buffer.from([0xff]))],
  ['invalid source path encoding', 'SOURCE-PATH-FAILED', '.java', path =>
    writeFileSync(Buffer.concat([Buffer.from(join(path, 'src') + '/'), Buffer.from([0xff]), Buffer.from('.java')]), helloSource)],
  ['directory link', 'SOURCE-SYMLINK-DIRECTORY', 'linked-dir', path =>
    symlinkSync('src', join(path, 'linked-dir'), 'dir')],
  ['source in a different project', 'SOURCE-OUTSIDE-ROOT', 'Neighbor.java', (path, t) => {
    const neighbor = project(t, {'Neighbor.java': 'class Neighbor {}'});
    symlinkSync(join(neighbor, 'src/Neighbor.java'), join(path, 'src/Neighbor.java'));
  }],
  ['duplicate source identity', 'SOURCE-ALIAS', 'src/HelloWorld.java', path =>
    symlinkSync('HelloWorld.java', join(path, 'src/Alias.java'))],
  ['missing source link target', 'SOURCE-READ-FAILED', 'Missing.java', path =>
    symlinkSync('absent', join(path, 'src/Missing.java'))],
];

for (const [name, code, detail, prepare] of javaInputs) {
  const portable = code === 'SOURCE-EMPTY' || code === 'SOURCE-DECODE-FAILED';
  const encodingUnavailable = code === 'SOURCE-PATH-FAILED' && process.platform === 'darwin';
  test('Java source loader rejects ' + name, {skip: encodingUnavailable || (!portable && process.platform === 'win32')}, t => {
    const path = project(t, {'HelloWorld.java': helloSource});
    prepare(path, t);
    const entry = 'src/HelloWorld.java#HelloWorld.addOne';
    const diagnostic = failure(run([json, 'source', path, entry]), code, 'INPUT');
    assert.equal(diagnostic.stage, 'load');
    assert.ok(diagnostic.details.join('\n').includes(detail), JSON.stringify(diagnostic));
  });
}

test('Java source loader reports the directory where the open-file limit is reached', {
  skip: process.platform === 'win32',
}, t => {
  const path = project(t, {'HelloWorld.java': helloSource});
  const deep = join(path, 'nested');
  mkdirSync(join(deep, ...Array(40).fill('child')), {recursive: true});
  const result = spawnSync('bash', [
    '-c', 'ulimit -n 32 && exec "$@"', 'source-budget',
    join(root, 'implementation/tools/normalizer'), json, 'source', path,
    'src/HelloWorld.java#HelloWorld.addOne',
  ], {cwd: root, encoding: 'utf8', timeout: 120_000});
  if (result.error) throw result.error;
  const diagnostic = failure(result, 'SOURCE-WALK-FAILED', 'INPUT');
  assert.equal(diagnostic.stage, 'load');
  assert.ok(diagnostic.details.some(detail => detail.startsWith(deep + '/')));
});

test('Java source loader rejects non-regular source', {skip: process.platform === 'win32'}, t => {
  const path = project(t, {'HelloWorld.java': helloSource});
  const fifo = join(path, 'src/Extra.java');
  const create = spawnSync('mkfifo', [fifo], {encoding: 'utf8'});
  if (create.error) throw create.error;
  assert.equal(create.status, 0, create.stderr);
  const result = run([json, 'source', path, 'src/HelloWorld.java#HelloWorld.addOne']);
  const diagnostic = failure(result, 'SOURCE-READ-FAILED', 'INPUT');
  assert.equal(diagnostic.stage, 'load');
  assert.ok(diagnostic.details.join('\n').includes(fifo));
});

test('invalid UTF-8 is rejected before every TypeScript source path parses it', t => {
  const invalid = Buffer.concat([Buffer.from('export function run(): string { return "'), Buffer.from([0xff]), Buffer.from('"; }')]);
  const path = project(t, {
    'invalid.ts': invalid,
    'linked.ts': 'import { run as imported } from "./invalid.js"; export function run(): string { return imported(); }',
    'page.ts': Buffer.concat([Buffer.from('/** @N componentProp Card#total.title */\n'), invalid]),
    'valid.ts': 'export function run(): string { return "\uFFFD"; }',
  });
  for (const [args, location] of [
    [['module', path, '--entry', 'src/invalid.ts#run'], 'src/invalid.ts'],
    [['module', path, '--entry', 'src/linked.ts#run'], 'src/invalid.ts'],
    [['scenario', 'frontend-vo-consumption', path, '--entry', 'src/page.ts#run'], 'src/page.ts'],
  ]) {
    const diagnostic = failure(run([json, ...args]), 'SOURCE-DECODE-FAILED', 'INPUT');
    assert.equal(diagnostic.location, location);
  }
  const legitimate = run([json, 'module', path, '--entry', 'src/valid.ts#run']);
  assert.equal(legitimate.status, 0, legitimate.stderr);
  assert.match(legitimate.stdout, /\uFFFD/);
});

test('a result-sink failure emits only one structured diagnostic', {skip: process.platform !== 'linux'}, t => {
  const path = project(t, {'Entry.java': 'class Entry { static int run() { return 1; } }'});
  const full = openSync('/dev/full', 'w');
  t.after(() => closeSync(full));
  const result = run([json, 'source', path, 'src/Entry.java#Entry.run'], {
    NORMALIZER_DEBUG_CATEGORIES: 'kernel_execution.node',
  }, ['ignore', full, 'pipe']);
  const diagnostic = failure({...result, stdout: ''}, 'NORM-RESULT-TRANSPORT', 'ENVIRONMENT');
  assert.match(diagnostic.details[0], /unable to write PERS/);
});

test('an unknown scenario is rejected as usage before input or toolchain work', () => {
  const result = run([json, 'scenario', 'frontend-vo-consumptin', '/missing-root', '--entry', 'src/page.ts#run'],
    {CARGO: '/nonexistent-cargo'});
  const diagnostic = failure(result, 'NORM-USAGE', 'USAGE', 2);
  assert.match(diagnostic.details[0], /frontend-vo-consumptin/);
});

test('invalid budgets do not fall back; valid budget exhaustion stays distinct', t => {
  const path = project(t, {'Entry.java': 'class Entry { static int run(int x) { return x + 1; } }'});
  const args = [json, 'source', path, 'src/Entry.java#Entry.run'];
  for (const key of ['NORMALIZER_MATH_MAX_STEPS', 'NORMALIZER_MATH_MAX_CANDIDATE_NODES', 'NORMALIZER_MATH_MAX_PROOF_NODES']) {
    const diagnostic = failure(run(args, {[key]: 'typo'}), 'NORM-BUDGET-CONFIG', 'ENVIRONMENT');
    assert.match(diagnostic.details[0], new RegExp(key));
  }
  failure(run(args, {NORMALIZER_MATH_MAX_STEPS: '1'}), 'NORM-ANALYSIS-INCOMPLETE', 'ANALYSIS_INCOMPLETE');
});

test('exhausting the LET plan search reports incomplete analysis without a partial result', () => {
  const path = join(root, 'tests/seeds/primary/kernel/canonical-form/case-let-eligibility/cases/expr-case-when-let-extraction/CaseReuse.difference/original');
  const args = [json, 'source', path, 'src/CaseReuse.java#CaseReuse.difference'];
  // This budget permits operand normalization and reaches LET planning for the two repeated sums.
  const diagnostic = failure(run(args, { NORMALIZER_MATH_MAX_CANDIDATE_NODES: '150' }),
    'NORM-ANALYSIS-INCOMPLETE', 'ANALYSIS_INCOMPLETE');
  assert.match(diagnostic.details.join('\n'), /LET candidate budget exhausted/);
});

test('linked helper arguments acquire in source order even when unused', t => {
  const path = project(t, {
    'helper.ts': 'export function ignore(first: string, second: string): string { return "fixed"; }\n'
      + 'export function inside(raw: string): string { return raw.trim(); }',
    'reached.ts': 'import { ignore } from "./helper.js";\n'
      + 'export function run(raw: string, flag: boolean): string { return ignore(flag ? raw : raw.trim(), raw.toUpperCase()); }',
    'dead.ts': 'import { ignore } from "./helper.js";\n'
      + 'export function run(raw: string): string { return ignore(true ? raw : raw.trim(), raw); }',
    'callee.ts': 'import { inside } from "./helper.js";\n'
      + 'export function run(raw: string): string { return inside(raw); }',
  });
  const call = file => run([json, 'module', path, '--entry', 'src/' + file + '.ts#run']);
  const reached = failure(call('reached'), 'NORM-OUT-OF-SOURCE', 'ABORT');
  assert.equal(reached.target, 'raw.trim');
  assert.match(reached.location, /^src\/reached\.ts:2:/);
  const callee = failure(call('callee'), 'NORM-OUT-OF-SOURCE', 'ABORT');
  assert.match(callee.location, /^src\/helper\.ts:2:/);
  const dead = call('dead');
  assert.equal(dead.status, 0, dead.stderr);
  assert.match(dead.stdout, /^R: .*fixed/m);
});
