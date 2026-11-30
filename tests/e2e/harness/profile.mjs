import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

export function withoutProfile(env) {
  return Object.fromEntries(Object.entries(env).filter(([key]) =>
    !/^(NORMALIZER_(?:PROFILE_|DEBUG_|MATH_PROFILE_))/.test(key)));
}

export function assertKernelInputPrepare({ root, args, run, file, t }) {
  assert.doesNotMatch(run.stderr, /kernel_input\.stage/, file + ': profiling must be opt-in');
  const evidence = mkdtempSync(join(tmpdir(), 'normalizer-profile-'));
  t.after(() => rmSync(evidence, { recursive: true, force: true }));
  const log = join(evidence, 'profile.log');
  const profiled = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
    cwd: root, encoding: 'utf8', timeout: 120_000,
    env: {
      ...withoutProfile(process.env),
      NORMALIZER_PROFILE_LOG: log,
      NORMALIZER_DEBUG_CATEGORIES: 'kernel_input.stage',
    },
  });
  if (profiled.error) throw profiled.error;
  assert.equal(profiled.signal, null, file + ': profiled CLI terminated by signal');
  assert.equal(profiled.status, 0, profiled.stderr.trim() || file + ': profiled CLI failed');
  assert.equal(profiled.stdout, run.stdout, file + ': profiling must not change any PERS bytes');
  assert.doesNotMatch(profiled.stderr, /kernel_input\.stage/, file + ': selected events belong in the log');
  const events = readFileSync(log, 'utf8').trimEnd().split('\n');
  assert.equal(events.length, 1, file + ': expected exactly one selected prepare event');
  assert.match(events[0],
    /^schema=normalizer\.profile\/1 run_id=\S+ seq=1 ts_ms=\d+ category=kernel_input\.stage stage=prepare elapsed_us=\d+ methods=1$/,
    file + ': unexpected prepare event');
}
