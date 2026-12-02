// CLI orchestration: dispatcher, transport, and one authoritative diagnostic channel.
import { expectCondition, panic, reportFailure } from '../diagnostics/internal.mjs';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { lowerModule } from '../frontend/standalone.mjs';
import { entryLocator } from '../frontend/entry-locator.mjs';
import { lowerScenario } from '../scenarios/module-project.mjs';
import { invokeKernel } from './invoke-kernel.mjs';

function execute(kernel, input) {
  const directory = mkdtempSync(join(tmpdir(), 'normalizer-ts-'));
  try {
    for (const [file, text] of input.origins) writeFileSync(join(directory, file), text);
    const project = join(directory, 'Project.json');
    writeFileSync(project, JSON.stringify(input.project));
    const locator = input.project.entry_contexts[input.entry].function;
    return invokeKernel(kernel, ['--project', project, input.entry, locator]);
  } finally {
    rmSync(directory, {recursive: true, force: true});
  }
}

try {
  const [kernel, mode, ...args] = process.argv.slice(2);
  if (mode === 'module') {
    const [root, flag, entry] = args;
    if (flag !== '--entry' || !entry || args.length !== 3) panic.unreachable('invalid module invocation');
    process.exitCode = execute(kernel, lowerModule(root, entry));
  } else {
    expectCondition(mode === 'scenario', 'invalid TypeScript CLI mode');
    const [scene, root, flag, locator] = args;
    if (flag !== '--entry' || !locator || args.length !== 4) panic.unreachable('invalid scenario invocation');
    const fail = message => { throw new Error('SCENARIO_MODULE_INPUT: ' + message); };
    const {file, name} = entryLocator(locator, fail);
    process.exitCode = execute(kernel, lowerScenario({scene, root, file, name}));
  }
} catch (error) {
  reportFailure(error);
  process.exitCode = 1;
}
