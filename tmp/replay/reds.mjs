// Derive the red-case ledger from the exact official TAP run used for coverage.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [checkout, results] = process.argv.slice(2);
if (!checkout || !results) throw new Error('Usage: node reds.mjs FROZEN_CHECKOUT COVERAGE_RESULT_DIR');
const root = resolve(checkout);
const out = resolve(results);
const load = relative => import(pathToFileURL(join(root, relative)).href);
const { loadFixtureEntries } = await load('tests/e2e/harness/fixtures.mjs');
const { default: YAML } = await load('implementation/tools/frontend/node_modules/yaml/dist/index.js');
const baseline = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], {encoding:'utf8'}).trim();
const fixtures = [];
for (const { seedId, entry, scene, language, cases } of loadFixtureEntries(root)) {
  for (const fixture of cases) {
    fixtures.push({title:[seedId, entry, fixture.name].join(' / '), file:fixture.file,
      language:scene || language, intended:fixture.reject ? '拒绝' : '成功'});
  }
}

const lines = readFileSync(join(out, 'e2e.tap'), 'utf8').split(/\r?\n/);
const tests = new Map();
const red = [];
let resultCount;
let failCount;
let passCount;
for (let index = 0; index < lines.length; index++) {
  const line = lines[index];
  const summary = line.match(/^# (tests|pass|fail) (\d+)$/);
  if (summary) {
    if (summary[1] === 'tests') resultCount = Number(summary[2]);
    else if (summary[1] === 'pass') passCount = Number(summary[2]);
    else failCount = Number(summary[2]);
    continue;
  }
  const row = line.match(/^(not ok|ok) (\d+) - (.*)$/);
  if (!row) continue;
  const ordinal = Number(row[2]);
  assert.ok(!tests.has(ordinal) && fixtures[ordinal - 1], 'unmapped TAP ordinal: ' + ordinal);
  const fixture = fixtures[ordinal - 1];
  assert.equal(row[3].replaceAll('\\#','#'), fixture.title,
    'TAP title does not match the registered case at ordinal ' + ordinal);
  tests.set(ordinal, row[1]);
  if (row[1] !== 'not ok') continue;
  assert.equal(lines[index + 1], '  ---', 'no TAP diagnostic for ' + fixture.title);
  let ending = index + 2;
  while (ending < lines.length && lines[ending] !== '  ...') ending++;
  assert.ok(ending < lines.length, 'incomplete TAP diagnostic for ' + fixture.title);
  const snippet = lines.slice(index + 2, ending).map(x => x.replace(/^  /, ''));
  const document = YAML.parseDocument(snippet.join('\n'));
  // Node TAP may truncate an object as "'... 8470 more characters", which is not valid YAML.
  // Fall back to independently reading top-level scalar metadata, not skipping the case.
  let diag;
  if (!document.errors.length) diag = document.toJS();
  else {
    diag = {};
    for (const row of snippet) {
      const scalar = row.match(/^(error|message|name|code|failureType):\s*(.*)$/);
      if (!scalar) continue;
      const key = scalar[1];
      if (/^[>|][+-]?$/.test(scalar[2])) {
        const start = snippet.indexOf(row) + 1;
        const content = [];
        for (let next = start; next < snippet.length && /^  |^$/.test(snippet[next]); next++) {
          content.push(snippet[next].replace(/^  /, ''));
        }
        diag[key] = content.join('\n');
      } else {
        diag[key] = scalar[2].replace(/^['"]|['"]$/g,'');
      }
    }
  }
  index = ending;
  const error = String(diag?.error ?? diag?.message ?? diag?.name ?? '测试失败');
  const summaryKind = error.match(/\[((?:NORM|SOURCE)-[A-Z0-9-]+)\]/)?.[1]
    ?? (/Expected values to be strictly deep-equal/.test(error) ? 'PERS 断言' : (diag?.code ?? diag?.failureType ?? '断言失败'));
  const detail = error.replace(/(?:\/tmp\/|\/workspace\/)[^\s()]+/g, '[本次运行路径]').slice(0,1000);
  red.push([ordinal, fixture.file, fixture.title, fixture.language, fixture.intended, summaryKind, detail]);
}
assert.equal(resultCount, fixtures.length);
assert.equal(tests.size, resultCount);
assert.equal(red.length, failCount);
assert.equal(passCount + failCount, resultCount);
assert.equal(new Set(red.map(row => row[1])).size, red.length);
const cell = val => String(val).replaceAll('\t','\\t').replace(/\r?\n/g,'\\n').trimEnd();
const header = ['ordinal','case_file','test','entry_kind','expected_outcome','failure_kind','diagnostic_excerpt'];
writeFileSync(join(out,'标红账本.tsv'), [header, ...red].map(row=>row.map(cell).join('\t')).join('\n')+'\n');
writeFileSync(join(out,'标红账本.md'), '# 标红账本\n\n'
  + '与盲点账本使用同一提交和同一轮正式 CLI E2E。未复跑，也未将诊断专项另算进来。\n\n'
  + '- 基线：`'+baseline+'`\n- 正式 E2E：'+resultCount+'，通过 '+passCount+'，失败 '+failCount+'。\n'
  + '- 标红分母：**'+failCount+'** 个失败用例，每个正式用例只计一次。\n'
  + '- [逐项明细](标红账本.tsv)记录用例位置、预期拒绝或成功、失败类型和诊断摘要。\n');
writeFileSync(join(out,'red-summary.json'),JSON.stringify({baseline,tests:resultCount,pass:passCount,fail:failCount},null,2)+'\n');
console.log('标红分母', failCount, '／ 正式 E2E', resultCount);
