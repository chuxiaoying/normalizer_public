// Inspect standalone and scenario IR handoffs, not the engine's PERS.
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { lowerModule } from '../../implementation/tools/frontend/standalone.mjs';
import { lowerScenario } from '../../implementation/tools/scenarios/module-project.mjs';

function project(t, file, source) {
  const root = mkdtempSync(join(tmpdir(), 'normalizer-ts-handoff-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, 'src'));
  writeFileSync(join(root, file), source);
  return root;
}

function bodyOf({ project, entry }) {
  assert.equal(project.schema, 'normalizer.kernel-input/1');
  return project.functions[entry].body;
}

test('literal guard and its unavailable call survive the standalone handoff', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, 'export function run(raw: string): string { return false ? raw.trim() : raw; }');
  const body = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(body.op, 'if');
  assert.deepEqual(body.cond, { op: 'const', type: 'bool', value: false });
  assert.equal(body.then.op, 'source.unavailable_call');
  assert.equal(body.then.target, 'raw.trim');
  assert.deepEqual(body.then.operands, [{ op: 'var', name: 'raw' }]);
  assert.deepEqual(body.else, { op: 'var', name: 'raw' });
});

test('a definitely reached, bodyless callable still becomes IR before abort belongs to the engine', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(source: { read: () => number }): number {
    const value = source.read();
    return value + 1;
  }`);
  const body = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(body.op, 'action');
  assert.deepEqual(body.steps.map(step => step.op), ['let', 'return']);
  assert.equal(body.steps[0].value.op, 'source.unavailable_call');
  assert.equal(body.steps[0].value.target, 'source.read');
  assert.match(body.steps[0].value.location, /^src\/Entry\.ts#run:/);
  assert.equal(body.steps[1].value.op, 'add');
});

test('VO consumption retains both state reads under a literal guard', t => {
  const file = 'src/Page.ts';
  const root = project(t, file, `/** @N entryState */
  const view: { oldLabel: string; newLabel: string } = { oldLabel: '', newLabel: '' };
  /** @N componentProp Card#summary.caption */
  export function caption(): string { return false ? view.oldLabel : view.newLabel; }`);
  const body = bodyOf(lowerScenario({ scene: 'frontend-vo-consumption', root, file, name: 'caption' }));
  assert.deepEqual(body, {
    op: 'if',
    cond: { op: 'const', type: 'bool', value: false },
    then: { op: 'source.state_value', path: ['view', 'oldLabel'] },
    else: { op: 'source.state_value', path: ['view', 'newLabel'] },
  });
});

test('tuple helper acquires arguments and hands off both return plans', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `type Reply = { ok: boolean };
  type Receipt = [error: string | undefined, result?: Reply, ...trace: string[]];
  function receipt(failed: boolean): Receipt {
    if (failed) return ["offline"];
    return [undefined, { ok: true }, "sent"];
  }
  export function run(): number {
    const [error, result, ...trace] = receipt(false);
    return error === undefined && result?.ok ? trace.length : 0;
  }`);
  const body = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(body.op, 'action');
  const [acquire, finish] = body.steps;
  assert.equal(acquire.op, 'let');
  assert.deepEqual(acquire.value, { op: 'const', type: 'bool', value: false });
  assert.equal(finish.op, 'return');
  assert.equal(finish.value.op, 'value.observe_tuple');
  const { tuple } = finish.value;
  assert.equal(tuple.kind, 'branch');
  assert.deepEqual(tuple.cond, { op: 'var', name: acquire.name });
  assert.equal(tuple.yes.kind, 'literal');
  assert.equal(tuple.no.kind, 'literal');
  assert.equal(tuple.no.items.length, 3);
});

test('VO production keeps an external call, its wait and the dependent write in order', t => {
  const file = 'src/Page.ts';
  const root = project(t, file, `interface Client { read(): Promise<number>; }
  /** @N external */
  declare const client: Client;
  /** @N entryState */
  const view = { total: 0 };
  export async function load(): Promise<void> {
    const total = await client.read();
    view.total = total;
  }`);
  const handoff = lowerScenario({ scene: 'frontend-vo-production', root, file, name: 'load' });
  const body = bodyOf(handoff);
  assert.equal(body.op, 'settled');
  assert.deepEqual(body.steps.slice(0, 3).map(step => step.op), ['task_invoke', 'task_wait', 'write_state']);
  const [call, wait, write] = body.steps;
  assert.equal(handoff.project.ports[call.port].endpoint, file + '#client.read');
  assert.deepEqual(wait.task, { op: 'var', name: call.name });
  assert.deepEqual(write.target, ['view', 'total']);
  assert.deepEqual(write.value, { op: 'var', name: wait.name });
});
