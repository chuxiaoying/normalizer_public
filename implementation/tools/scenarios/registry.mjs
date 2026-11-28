// The same scene inventory drives CLI dispatch, interpretation and E2E admission.
import { readFileSync } from 'node:fs';

const frontendScenarios = new Map(readFileSync(new URL('./registry.tsv', import.meta.url), 'utf8')
  .trimEnd().split('\n').map(record => record.split('|')));

export function frontendScenario(scene) {
  return frontendScenarios.get(scene);
}
