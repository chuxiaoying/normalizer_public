import { reportFailure } from '../diagnostics/internal.mjs';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { invokeKernel } from '../frontend/invoke-kernel.mjs';
import { buildModuleProject } from './module-project.mjs';
import { entryLocator } from '../frontend/entry-locator.mjs';

const [kernel, scene, root, entryFlag, entry, ...extra] = process.argv.slice(2);
let directory;
try {
  const fail = message => { throw new Error('SCENARIO_MODULE_INPUT: ' + message); };
  if (entryFlag !== '--entry' || !entry || extra.length) {
    throw new Error('invariant: invalid arguments passed to scenario runner');
  }
  const {file, name} = entryLocator(entry, fail);
  directory = mkdtempSync(join(tmpdir(), 'normalizer-scenario-'));
  const project = buildModuleProject({scene, root, file, name, directory});
  process.exitCode = invokeKernel(kernel, ['--project', project.projectPath, project.entry]);
} catch (error) {
  reportFailure(error);
  process.exitCode = 1;
} finally {
  if (directory) rmSync(directory, { recursive: true, force: true });
}
