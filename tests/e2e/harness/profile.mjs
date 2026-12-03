import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { assertRejection } from './rejection.mjs';
import { assertCliCoverageProfile } from './cli-coverage-profile.mjs';

export function withoutProfile(env) {
  return Object.fromEntries(Object.entries(env).filter(([key]) =>
    key !== 'NORMALIZER_DIAGNOSTIC_DEBUG' &&
    !/^NORMALIZER_(?:PROFILE_|DEBUG_|MATH_PROFILE(?:_|$))/.test(key)));
}

function profileRun({ root, args, run, file, t }, profileEnv) {
  const evidence = mkdtempSync(join(tmpdir(), 'normalizer-profile-'));
  t.after(() => rmSync(evidence, { recursive: true, force: true }));
  const log = join(evidence, 'profile.log');
  const profiled = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
    cwd: root, encoding: 'utf8', timeout: 120_000,
    env: {
      ...withoutProfile(process.env),
      ...profileEnv(log),
    },
  });
  if (profiled.error) throw profiled.error;
  assert.equal(profiled.signal, null, file + ': profiled CLI terminated by signal');
  assert.equal(profiled.status, 0, profiled.stderr.trim() || file + ': profiled CLI failed');
  assert.equal(profiled.stdout, run.stdout, file + ': profiling must not change any PERS bytes');
  return { profiled, events: readFileSync(log, 'utf8').trimEnd().split('\n') };
}

export function assertProfile(mode, input) {
  const { run, file } = input;
  if (assertCliCoverageProfile(mode, input, withoutProfile(process.env))) return;
  if (mode === 'kernel-control-path') {
    const { root, args } = input;
    const [source, target] = args[2].split('#');
    const badSource = source.replace(/\.java$/, '\t.java');
    const originalFile = join(args[1], source);
    const badFile = join(args[1], badSource);
    renameSync(originalFile, badFile);
    try {
      const result = spawnSync(join(root, 'implementation/tools/normalizer'),
        [args[0], args[1], badSource + '#' + target], {
          cwd: root, encoding: 'utf8', timeout: 120_000, env: withoutProfile(process.env),
        });
      if (result.error) throw result.error;
      assert.equal(result.signal, null, file + ': CLI terminated by signal');
      assertRejection(result, file, ['[NORM-PROJECT]', 'stage=carrier',
        'business entry needs an unambiguous project-relative source path and invocation'],
      'PREPROCESS_REQUIRED', 'location=kernel-input/1');
    } finally {
      renameSync(badFile, originalFile);
    }
    return;
  }
  if (mode === 'kernel-stderr-event-budget') {
    const { root, args } = input;
    const execute = (category, maxEvents) => {
      const result = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
        cwd: root, encoding: 'utf8', timeout: 120_000,
        env: { ...withoutProfile(process.env), NORMALIZER_DEBUG_CATEGORIES: category,
          NORMALIZER_DEBUG_MAX_EVENTS: String(maxEvents) },
      });
      if (result.error) throw result.error;
      assert.equal(result.signal, null, file + ': debug CLI terminated by signal');
      assert.equal(result.status, 0, result.stderr.trim() || file + ': debug CLI failed');
      assert.equal(result.stdout, run.stdout, file + ': debugging must not change any PERS bytes');
      return result.stderr.trim().split('\n').filter(Boolean);
    };
    assert.doesNotMatch(run.stderr, /\[normalizer:/, file + ': debugging must be opt-in');
    const first = execute('*', 1);
    assert.equal(first.length, 1, file + ': wildcard debugging must stop at the event limit');
    assert.match(first[0], /^\[normalizer:[a-z_.]+#1\] /);
    const metrics = execute('kernel_execution.metrics', 4);
    assert.equal(metrics.length, 1, file + ': only execution metrics should reach stderr');
    assert.match(metrics[0], /^\[normalizer:kernel_execution\.metrics#1\] phase=kernel_execution status=completed .*observable_boundary=true(?: |$)/);
    return;
  }
  if (mode === 'math-candidate-fallback') {
    const { root, args, candidateBudget = 70 } = input;
    const limited = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
      cwd: root, encoding: 'utf8', timeout: 120_000,
      env: { ...withoutProfile(process.env), NORMALIZER_MATH_MAX_CANDIDATE_NODES: String(candidateBudget) },
    });
    if (limited.error) throw limited.error;
    assert.equal(limited.signal, null, file + ': CLI terminated by signal');
    assert.equal(limited.status, 0, limited.stderr.trim() || file + ': limited candidate CLI failed');
    assert.equal(limited.stdout, run.stdout, file + ': candidate fallback must preserve the complete PERS');
    return;
  }
  if (mode === 'diagnostic-debug') {
    const { root, args, locator, rejection } = input;
    const debug = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
      cwd: root, encoding: 'utf8', timeout: 120_000,
      env: { ...withoutProfile(process.env), NORMALIZER_DIAGNOSTIC_DEBUG: '1' },
    });
    if (debug.error) throw debug.error;
    assert.equal(debug.signal, null, file + ': diagnostic debug terminated by signal');
    assertRejection(debug, locator, rejection.fragments, rejection.kind, rejection.location);
    return;
  }
  if (mode === 'math-step-exhaustion' || mode === 'math-nested-step-exhaustion' || mode === 'math-candidate-exhaustion') {
    const nested = mode === 'math-nested-step-exhaustion';
    const candidate = mode === 'math-candidate-exhaustion';
    const { root, args } = input;
    const limited = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
      cwd: root, encoding: 'utf8', timeout: 120_000,
      env: { ...withoutProfile(process.env), ...(candidate
        ? { NORMALIZER_MATH_MAX_CANDIDATE_NODES: String(input.candidateBudget ?? 0) }
        : { NORMALIZER_MATH_MAX_STEPS: nested ? '2' : '0' }) },
    });
    if (limited.error) throw limited.error;
    assert.equal(limited.signal, null, file + ': CLI terminated by signal');
    assertRejection(limited, file, ['[NORM-ANALYSIS-INCOMPLETE]', 'kind=ANALYSIS_INCOMPLETE', 'panic_kind=CAPACITY',
      candidate ? 'normalization candidate_nodes budget exhausted'
        : nested ? 'normalization steps budget exhausted' : 'normalization steps budget exhausted after 0 steps']);
    return;
  }
  if (mode === 'manifest-directory-unreadable') {
    const { root, args, t } = input;
    const directory = join(args[1], 'private-dependencies');
    if (typeof process.geteuid !== 'function' || process.geteuid() === 0) {
      t.diagnostic('The permission contrast requires an unprivileged POSIX account');
      return;
    }
    const originalMode = statSync(directory).mode & 0o777;
    chmodSync(directory, 0);
    try {
      try {
        readdirSync(directory);
        t.diagnostic('This filesystem does not enforce the requested directory mode');
        return;
      } catch (error) {
        if (error.code !== 'EACCES' && error.code !== 'EPERM') throw error;
      }
      const denied = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
        cwd: root, encoding: 'utf8', timeout: 120_000, env: withoutProfile(process.env),
      });
      if (denied.error) throw denied.error;
      assert.equal(denied.signal, null, file + ': CLI terminated by signal');
      assertRejection(denied, file, [
        '[NORM-INPUT-MANIFEST]', 'kind=INPUT', 'stage=manifest', 'private-dependencies',
      ]);
    } finally {
      chmodSync(directory, originalMode);
    }
    return;
  }
  if (mode === 'math-budget-config') {
    const { root, args } = input;
    const rejected = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
      cwd: root, encoding: 'utf8', timeout: 120_000,
      env: { ...withoutProfile(process.env), NORMALIZER_MATH_MAX_PROOF_NODES: 'not-a-number' },
    });
    if (rejected.error) throw rejected.error;
    assert.equal(rejected.signal, null, file + ': CLI terminated by signal');
    const invalidBudget = ['[NORM-BUDGET-CONFIG]', 'kind=ENVIRONMENT', 'NORMALIZER_MATH_MAX_PROOF_NODES'];
    assertRejection(rejected, file, invalidBudget);
    // Unix allows non-UTF-8 values; Node's env object would first transcode the byte.
    const nonUtf8 = spawnSync('bash', ['-c',
      String.raw`export NORMALIZER_MATH_MAX_PROOF_NODES="$(printf '\377')"; exec "$@"`,
      'normalizer-budget', join(root, 'implementation/tools/normalizer'), ...args],
    { cwd: root, encoding: 'utf8', timeout: 120_000, env: withoutProfile(process.env) });
    if (nonUtf8.error) throw nonUtf8.error;
    assert.equal(nonUtf8.signal, null, file + ': CLI terminated by signal');
    assertRejection(nonUtf8, file, invalidBudget);
    return;
  }
  if (mode === 'math-cache-eviction') {
    const { profiled, events } = profileRun(input, log => ({
      NORMALIZER_MATH_PROFILE_LOG: log, NORMALIZER_MATH_PROFILE_SLOW_MS: '60000',
    }));
    assert.doesNotMatch(run.stderr + profiled.stderr, /^math\.cache\.evict /m, file + ': cache diagnostics belong in the profile log');
    assert.ok(events.some(event => {
      const fields = /^math\.cache\.evict category=\S+ before=([1-9]\d*) removed=([1-9]\d*) after=(\d+) total=[1-9]\d*$/.exec(event);
      return fields && Number(fields[1]) - Number(fields[2]) === Number(fields[3]);
    }), file + ': expected bounded cache eviction without altering the complete PERS');
    return;
  }
  if (mode === 'math-let-budget') {
    // The earlier math pass and the final LET search consume the same configured
    // threshold differently. Try a small bounded set to distinguish them.
    const trials = [32, 64, 96, 128, 192, 256].map(limit =>
      spawnSync(join(input.root, 'implementation/tools/normalizer'), input.args, {
        cwd: input.root, encoding: 'utf8', timeout: 120_000,
        env: { ...withoutProfile(process.env), NORMALIZER_MATH_MAX_CANDIDATE_NODES: String(limit) },
      }));
    for (const run of trials) {
      if (run.error) throw run.error;
      assert.equal(run.signal, null, file + ': LET budget control terminated by signal');
    }
    const target = trials.find(run => run.stderr.includes('LET candidate budget exhausted'));
    assert.ok(target, file + ': expected rejection from LET search, not from an earlier candidate limit');
    assertRejection(target, file, ['[NORM-ANALYSIS-INCOMPLETE]', 'kind=ANALYSIS_INCOMPLETE',
      'panic_kind=CAPACITY', 'LET candidate budget exhausted', 'no canonical result was produced']);
    return;
  }
  if (mode === 'math-profile-sink') {
    profileRun(input, log => ({ NORMALIZER_MATH_PROFILE: 'true', NORMALIZER_PROFILE_LOG: log, NORMALIZER_MATH_PROFILE_SLOW_MS: '0' }));
    for (const flag of ['0', 'true']) {
      const configured = spawnSync(join(input.root, 'implementation/tools/normalizer'), input.args, {
        cwd: input.root, encoding: 'utf8', timeout: 120_000,
        env: { ...withoutProfile(process.env), NORMALIZER_MATH_PROFILE: flag,
          NORMALIZER_PROFILE_LOG: input.args[1], NORMALIZER_MATH_PROFILE_SLOW_MS: '0' },
      });
      if (configured.error) throw configured.error;
      assert.equal(configured.signal, null, file + ': CLI terminated by signal');
      assert.equal(configured.status, 0, configured.stderr.trim() || file + ': profile sink must not reject source');
      assert.equal(configured.stdout, run.stdout, file + ': logging controls must preserve complete PERS');
    }
    return;
  }
  if (mode === 'math-relation') {
    const { events } = profileRun(input, log => ({ NORMALIZER_MATH_PROFILE_LOG: log }));
    assert.ok(events.some(event => /^math\.relation\.scope input_size=[1-9]\d* output_size=\d+ elapsed_us=\d+ budget_remaining=\S+ skip_reason=(?:null|no_rewrite)$/.test(event)),
      file + ': expected a relation normalization event without changing any PERS bytes');
    return;
  }
  if (mode === 'math-normalize') {
    const { profiled, events } = profileRun(input, log => ({
      NORMALIZER_MATH_PROFILE_LOG: log, NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
      NORMALIZER_MATH_MAX_CACHE_ENTRY_NODES: '65536',
    }));
    assert.doesNotMatch(profiled.stderr, /^math\.normalize /m, file + ': math events belong in the log');
    assert.ok(events.some(event => /^math\.normalize elapsed_ms=\d+ iterations=[1-9]\d* input_size=\d+ input_depth=\d+ output_size=\d+ output_depth=\d+$/.test(event)), file + ': expected a math fixed-point summary');
    const cacheHit = /^math\.normalize\.cache_hit count=[1-9]\d* size=\d+ depth=\d+$/;
    const cacheMiss = /^math\.normalize\.cache_miss count=[1-9]\d* size=\d+ depth=\d+$/;
    assert.ok(events.some(event => cacheHit.test(event)), file + ': expected normal retention to reuse an expression');
    const constrained = profileRun(input, log => ({
      NORMALIZER_MATH_PROFILE_LOG: log, NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
      NORMALIZER_MATH_MAX_CACHE_ENTRY_NODES: '1',
    }));
    assert.ok(constrained.events.some(event => cacheMiss.test(event)), file + ': expected recomputation under the cache entry limit');
    assert.ok(!constrained.events.some(event => cacheHit.test(event)), file + ': oversized entries must not be retained');
    return;
  }
  if (mode === 'math-affine-budget') {
    for (const proofNodes of ['1', '16', '20', '24']) {
      const limited = profileRun(input, log => ({
        NORMALIZER_MATH_PROFILE_LOG: log, NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
        NORMALIZER_MATH_MAX_PROOF_NODES: proofNodes,
      }));
      assert.ok(limited.events.some(event => /^math\.normalize elapsed_ms=\d+ iterations=[1-9]\d* /.test(event)),
        file + ': expected normalization to complete under explicit proof budget ' + proofNodes);
    }
    return;
  }
  if (mode === 'math-casewhen-group') {
    const category = 'math.casewhen.group';
    assert.ok(!run.stderr.includes(category), file + ': profiling must be opt-in');
    const { profiled, events } = profileRun(input, log => ({
      NORMALIZER_MATH_PROFILE_LOG: log, NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
    }));
    assert.ok(!profiled.stderr.includes(category), file + ': math events belong in the log');
    const groups = events.filter(event => event.startsWith(category + ' '));
    assert.ok(groups.length > 0, file + ': missing CASE grouping events');
    let shrank = false;
    for (const event of groups) {
      const fields = event.match(/^math\.casewhen\.group input_size=([1-9]\d*) output_size=([1-9]\d*) elapsed_us=\d+ budget_remaining=\d+ skip_reason=(null|no_rewrite)$/);
      assert.ok(fields, file + ': malformed CASE grouping event: ' + event);
      shrank ||= fields[3] === 'null' && Number(fields[2]) < Number(fields[1]);
    }
    assert.ok(shrank, file + ': expected a CASE grouping rewrite to reduce the expression size');
    return;
  }
  if (mode === 'math-coverage-proof' || mode === 'math-proof-budget') {
    const category = /^math\.proof\.conditions_cover_all(?:[. ]|$)/m;
    assert.doesNotMatch(run.stderr, category, file + ': proof profiling must be opt-in');
    const { profiled, events } = profileRun(input, log => ({
      NORMALIZER_MATH_PROFILE_LOG: log, NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
    }));
    assert.doesNotMatch(profiled.stderr, category, file + ': proof events belong in the log');
    const summary = /^math\.proof\.conditions_cover_all input_size=[1-9]\d* output_size=([01]) elapsed_us=\d+ budget_remaining=\d+ skip_reason=\S+$/;
    assert.ok(events.some(event => summary.test(event)), file + ': expected a coverage proof summary');
    if (mode === 'math-proof-budget') {
      const limited = profileRun(input, log => ({
        NORMALIZER_MATH_PROFILE_LOG: log, NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
        NORMALIZER_MATH_MAX_PROOF_NODES: '0',
      }));
      for (const proof of ['conditions_cover_all', 'path_implies']) {
        const prefix = 'math.proof.' + proof + ' ';
        assert.ok(limited.events.some(event =>
          event.startsWith(prefix) &&
          / input_size=[1-9]\d* output_size=0 elapsed_us=\d+ budget_remaining=\d+ skip_reason=run_proof_budget$/.test(event)
        ), file + ': expected a conservative proof-budget decline for ' + proof);
      }
    }
    return;
  }
  if (mode === 'math-coverage-input-size') {
    const { events } = profileRun(input, log => ({
      NORMALIZER_MATH_PROFILE_LOG: log,
      NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
    }));
    assert.ok(events.some(event =>
      /^math\.proof\.conditions_cover_all input_size=[1-9]\d* output_size=0 elapsed_us=\d+ budget_remaining=\d+ skip_reason=input_size_budget$/.test(event)),
    file + ': decline the oversized combined guards without changing the business result');
    return;
  }
  if (mode === 'math-proof-at-input-limit') {
    const { events } = profileRun(input, log => ({
      NORMALIZER_MATH_PROFILE_LOG: log,
      NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
      NORMALIZER_MATH_MAX_PROOF_NODES: '1000000',
    }));
    assert.ok(events.some(event =>
      /^math\.proof\.path_implies input_size=32768 output_size=[01] elapsed_us=\d+ budget_remaining=\d+ skip_reason=null$/.test(event)),
    file + ': at the single-input bound, continue without the extra NOT proof candidate');
    return;
  }
  if (mode === 'math-proof-input-size') {
    const proof = /^math\.proof\.path_implies input_size=([1-9]\d*) output_size=0 elapsed_us=\d+ budget_remaining=\d+ skip_reason=(\S+)$/;
    const read = proofNodes => profileRun(input, log => ({
      NORMALIZER_MATH_PROFILE_LOG: log,
      NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
      NORMALIZER_MATH_MAX_PROOF_NODES: proofNodes,
    })).events.map(event => event.match(proof)).filter(Boolean);
    const ordinary = read('32768');
    const larger = read('1000000');
    const size = ordinary.find(event => event[2] === 'run_proof_budget'
      && larger.some(other => other[1] === event[1] && other[2] === 'input_size_budget'));
    assert.ok(size, file + ': a larger cumulative budget must expose the per-proof size decision without changing PERS');
    return;
  }
  if (mode === 'math-path-proof') {
    const category = /^math\.proof\.path_implies(?:[. ]|$)/m;
    assert.doesNotMatch(run.stderr, category, file + ': proof profiling must be opt-in');
    const { profiled, events } = profileRun(input, log => ({
      NORMALIZER_MATH_PROFILE_LOG: log, NORMALIZER_MATH_PROFILE_SLOW_MS: '0',
    }));
    assert.doesNotMatch(profiled.stderr, category, file + ': proof events belong in the log');
    assert.ok(events.some(event => /^math\.proof\.path_implies\.normalize_fallback count=[1-9]\d* active_size=[1-9]\d* expr_size=[1-9]\d*$/.test(event)),
      file + ': expected a path implication fallback proof attempt');
    return;
  }
  if (['kernel-node-path', 'kernel-node-receipt-paths', 'kernel-node-choice-paths', 'kernel-node-identity-paths'].includes(mode)) {
    const category = 'kernel_execution.node';
    const maxEvents = 32;
    assert.doesNotMatch(run.stderr, /kernel_execution\.node/, file + ': profiling must be opt-in');
    const { profiled, events } = profileRun(input, log => ({
      NORMALIZER_PROFILE_LOG: log, NORMALIZER_DEBUG_CATEGORIES: category,
      NORMALIZER_DEBUG_MAX_EVENTS: String(maxEvents),
    }));
    assert.doesNotMatch(profiled.stderr, /kernel_execution\.node/, file + ': node events belong in the log');
    assert.ok(events.length <= maxEvents, file + ': node profile exceeds the requested event bound');
    const paths = new Set();
    const calls = [];
    let runId;
    for (const [index, event] of events.entries()) {
      const match = event.match(/^schema=normalizer\.profile\/1 run_id=(\S+) seq=(\d+) ts_ms=\d+ category=kernel_execution\.node step=\d+ node=.+ path=(.+)$/);
      assert.ok(match, file + ': malformed node event: ' + event);
      runId ??= match[1];
      assert.equal(match[1], runId, file + ': all events must belong to the profiled run');
      assert.equal(Number(match[2]), index + 1, file + ': node events must be sequential');
      paths.add(match[3]);
      const call = event.match(/ node=ExternalCall \{ contract: "([^"]+)"/);
      if (call) calls.push({ contract: call[1], path: match[3] });
    }
    if (mode === 'kernel-node-identity-paths') {
      const identities = (name, operator) => {
        const marker = ' node=Var { name: "' + name + '" } path=';
        const event = events.find(line => line.includes(marker));
        assert.ok(event, file + ': missing path for ' + name);
        const operands = event.split(marker)[1].split(' ' + operator + ' ');
        assert.equal(operands.length, 2, file + ': wrong identity comparison for ' + name);
        return operands.map(operand => {
          const reference = /HeapRef\((-?\d+)\)/.exec(operand);
          assert.ok(reference, file + ': missing heap identity in ' + operand);
          return reference[1];
        });
      };
      const same = identities('matchedFee', '==');
      assert.notEqual(same[0], same[1], file + ': the inputs need distinct symbolic identities');
      assert.deepEqual(identities('unmatchedFee', '!='), same);
      return;
    }
    if (mode === 'kernel-node-choice-paths') {
      const zeroPath = [...paths].find(path => /^\$t_\d+ == 0$/.test(path));
      assert.ok(zeroPath, file + ': missing zero branch for the first choice');
      const choice = zeroPath.split(' ')[0];
      assert.ok(events.some(event => event.endsWith('node=Var { name: "second" } path=' + zeroPath)),
        file + ': the zero branch must return the second choice');
      assert.ok(events.some(event => event.endsWith('node=Var { name: "first" } path=' + choice + ' != 0')),
        file + ': the nonzero branch must return the same first choice');
      return;
    }
    if (mode === 'kernel-node-receipt-paths') {
      assert.deepEqual(calls.map(call => call.contract), ['Nest.client.ok', 'Nest.client.ok2', 'Nest.client.ok3'],
        file + ': expected one event for each external call in evaluation order');
      assert.equal(calls[0].path, 'true');
      const firstValue = 'completion.value($e_0)';
      const secondValue = 'completion.value($e_1)';
      const firstReturned = 'NOT (completion.is_throw($e_0, "NErr"))';
      const secondReturned = 'NOT (completion.is_throw($e_1, "NErr"))';
      assert.equal(calls[1].path, firstValue + ' && ' + firstReturned);
      const bothTrue = ['CASE', '  WHEN ' + firstValue + ' THEN ' + secondValue, '  ELSE false', 'END'].join('\\n');
      assert.equal(calls[2].path, firstReturned + ' && (' + secondReturned + ' || NOT (' + firstValue + ')) && ' + bothTrue,
        file + ': the third call requires successful, true receipts from the first two calls');
      return;
    }
    for (const path of input.nodePaths ?? ['useFallback', 'NOT (useFallback)']) {
      assert.ok(paths.has(path.replaceAll('\n', '\\n')), file + ': missing node path ' + path);
    }
    return;
  }
  assert.equal(mode, 'kernel-input-prepare');
  assert.doesNotMatch(run.stderr, /kernel_input\.stage/, file + ': profiling must be opt-in');
  const { profiled, events } = profileRun(input, log => ({
    NORMALIZER_PROFILE_LOG: log, NORMALIZER_DEBUG_CATEGORIES: 'kernel_input.stage',
  }));
  assert.doesNotMatch(profiled.stderr, /kernel_input\.stage/, file + ': selected events belong in the log');
  assert.equal(events.length, 1, file + ': expected exactly one selected prepare event');
  assert.match(events[0],
    /^schema=normalizer\.profile\/1 run_id=\S+ seq=1 ts_ms=\d+ category=kernel_input\.stage stage=prepare elapsed_us=\d+ methods=1$/,
    file + ': unexpected prepare event');
}
