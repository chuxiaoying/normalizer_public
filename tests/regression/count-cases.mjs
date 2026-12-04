import { realpathSync } from 'node:fs';
import { regressionCases } from '../e2e/harness/regression-cases.mjs';

const { selected, unavailable } = regressionCases(realpathSync(process.argv[2]));
if (!selected.length) throw new Error('empty E2E suite');
console.log(JSON.stringify({ count: selected.length, titles: selected.map(test => test.title), unavailable }));
