import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

export function sourceDiff(original, prepared, file) {
  if (original === prepared) return '';
  const workspace = mkdtempSync(join(tmpdir(), 'normalizer-reader-diff-'));
  try {
    writeFileSync(join(workspace, 'original'), original);
    writeFileSync(join(workspace, 'prepared'), prepared);
    const contextLines = Math.max(original.split('\n').length, prepared.split('\n').length);
    const result = spawnSync('git', ['diff', '--no-index', '--no-color', '--no-ext-diff',
      '--no-textconv', '--text', '--unified=' + contextLines, '--', 'original', 'prepared'],
    { cwd:workspace, encoding:'utf8' });
    if (result.error) throw result.error;
    if (result.status !== 1) throw new Error('Could not compare ' + file + ': ' + result.stderr.trim());
    const hunk = result.stdout.indexOf('\n@@ ');
    if (hunk < 0) throw new Error('Git returned no source diff for ' + file);
    return '--- 原程序\n+++ ' + file + result.stdout.slice(hunk);
  } finally {
    rmSync(workspace, {recursive:true, force:true});
  }
}
