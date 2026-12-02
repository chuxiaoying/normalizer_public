import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { assertRejection } from './rejection.mjs';

// Keep the production CLI and its source compiler intact. Only supply
// operating-system failures at the documented Node-to-kernel seam.
const faultAdapter = String.raw`
const fs = require('node:fs');
const cp = require('node:child_process');
const path = require('node:path');
const {syncBuiltinESMExports} = require('node:module');
const actualSpawn = cp.spawnSync;
const actualMkdtemp = fs.mkdtempSync;
const failure = process.env.NORMALIZER_TEST_TRANSPORT_MODE;
const scratch = process.env.NORMALIZER_TEST_TRANSPORT_SCRATCH;
cp.spawnSync = (tool, args, options) => {
  if (Array.isArray(args) && args[0] === '--project') {
    if (failure === 'spawn') return actualSpawn(path.join(scratch, 'missing-kernel'), args, options);
    if (failure === 'interrupt') return actualSpawn(process.execPath, ['-e', "process.kill(process.pid, 'SIGTERM')"], options);
    if (failure === 'silent') return actualSpawn(process.execPath, ['-e', 'process.exit(1)'], options);
  }
  return actualSpawn(tool, args, options);
};
fs.mkdtempSync = (prefix, options) => {
  if (failure === 'temporary' && String(prefix).endsWith('normalizer-ts-'))
    return actualMkdtemp(path.join(scratch, 'missing-parent', 'normalizer-ts-'), options);
  return actualMkdtemp(prefix, options);
};
syncBuiltinESMExports();
`;

export function assertCliTransportProbe({root, args, file}, baseEnv) {
  const scratch = mkdtempSync(join(tmpdir(), 'normalizer-transport-test-'));
  try {
    const preload = join(scratch, 'transport-probe.cjs');
    writeFileSync(preload, faultAdapter);
    for (const [mode, code] of [
      ['spawn', 'NORM-RESULT-TRANSPORT'], ['interrupt', 'NORM-INTERRUPTED'],
      ['temporary', 'NORM-TEMP-IO'], ['silent', 'NORM-ENGINE-FAILURE'],
    ]) {
      const run = spawnSync(join(root, 'implementation/tools/normalizer'), args, {
        cwd: root, encoding: 'utf8', timeout: 120_000,
        env: {...baseEnv,
          NODE_OPTIONS: [baseEnv.NODE_OPTIONS, '--require=' + JSON.stringify(preload)].filter(Boolean).join(' '),
          NORMALIZER_TEST_TRANSPORT_MODE: mode, NORMALIZER_TEST_TRANSPORT_SCRATCH: scratch,
        },
      });
      if (run.error) throw run.error;
      assert.equal(run.signal, null);
      assertRejection(run, file + ' ' + mode, ['[' + code + ']']);
    }
  } finally {
    rmSync(scratch, {recursive: true, force: true});
  }
}
