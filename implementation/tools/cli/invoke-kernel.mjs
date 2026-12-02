import { spawnSync } from 'node:child_process';
import { DiagnosticFailure, panic } from '../diagnostics/internal.mjs';

// The public CLI owns the output transaction. Do not buffer kernel stdout
// in Node (spawnSync's default maxBuffer made valid large PERS fail).
export function invokeKernel(kernel, args) {
  const result = spawnSync(kernel, args, {
    stdio: ['ignore', 'inherit', 'inherit'],
  });
  if (result.error) throw new DiagnosticFailure('NORM-RESULT-TRANSPORT', result.error.message);
  if (result.status === null) {
    if (!result.signal) panic.unexpected('kernel returned neither an exit status nor a termination signal');
    throw new DiagnosticFailure('NORM-INTERRUPTED',
      'kernel stopped before producing a complete result (' + result.signal + ')');
  }
  return result.status;
}
