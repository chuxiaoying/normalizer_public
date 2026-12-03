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

test('a listener returns the guarded host call with its actual operand and source location', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(deliver: boolean): void {
    let pending: (() => string) | undefined;
    function register(handler: () => string) { pending = handler; }
    register(() => { return String(deliver); });
    if (deliver) pending!();
  }`);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const callback = Object.values(ir.functions).find(f => f.returns === 'text?');
  assert.deepEqual(callback.body.steps.at(-1).value, {
    op: 'source.unavailable_call', target: 'String', returns: 'text?',
    location: 'src/Entry.ts:4:29', operands: [{op: 'var', name: 'deliver'}],
  });
  const dispatch = ir.functions[entry].body.steps.find(step => step.op === 'branch');
  assert.deepEqual(dispatch.condition, {op: 'var', name: 'deliver'});
  assert.equal(dispatch.yes[0].op, 'invoke_closure_discard');
  assert.deepEqual(dispatch.no, []);
});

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

test('a standard call keeps both expanded tuple operands in their acquisition positions', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `import * as N from '@normalizer/stdlib';
    function fallback(): string {
      const acquired = N.currentTimeMillis();
      return "fallback";
    }
    export function run(raw: string | null): string {
      return N.defaultIfBlank(...([N.trim(raw), ...([fallback()] as const)] as const));
    }`);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const body = ir.functions[entry].body;
  assert.equal(body.op, 'value.text_default_if_blank');
  assert.deepEqual(body.value, {op: 'value.text_trim', value: {op: 'var', name: 'raw'}});
  assert.equal(body.fallback.op, 'invoke_arguments');
  assert.deepEqual(ir.functions[body.fallback.function].body.steps[0].value,
    {op: 'widen_integer', value: {op: 'source.clock'}});
});

test('native text guards keep the shared return after both source arms', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(value: unknown): string {
    if (typeof value === "string") {} else { throw new TypeError("expected text"); }
    return value;
  }`);
  const { steps } = bodyOf(lowerModule(root, file + '#run'));
  assert.deepEqual(steps.map(step => step.op), ['branch', 'return']);
  assert.equal(steps[0].condition.op, 'wide_text_test');
  assert.deepEqual(steps[0].yes, []);
  assert.deepEqual(steps[0].no.map(step => step.op), ['throw']);
  assert.deepEqual(steps[1].value, { op: 'wide_text_projection', value: { op: 'var', name: 'value' } });
});

test('a thrown local class keeps its constructor operands in field initialization order', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `const detail = "module";
    function code(): number { return 7; }
    class LocalFailure {
      reason = detail;
      code = code();
    }
    export function run(detail: number): number {
      if (detail > 0) throw new LocalFailure();
      return detail;
    }`);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [branch, returned] = ir.functions[entry].body.steps;
  const [thrown] = branch.yes;
  assert.equal(thrown.op, 'throw');
  assert.equal(thrown.class, 'LocalFailure');
  assert.deepEqual(ir.exceptions, {LocalFailure: 'LocalFailure'});
  assert.deepEqual(ir.entry_contexts[entry].types.LocalFailure, {fields: {reason: 'text', code: 'number'}});
  assert.equal(thrown.payload.nominal, 'LocalFailure');
  assert.equal(thrown.payload.op, 'construct_record');
  assert.deepEqual(thrown.payload.field_arguments, [['reason', 0], ['code', 1]]);
  assert.deepEqual(thrown.payload.arguments[0], {op: 'const', type: 'text?', value: 'module'});
  assert.equal(thrown.payload.arguments[1].op, 'invoke_arguments');
  assert.deepEqual(returned.value, {op: 'var', name: 'detail'});
});

test('a tail after two completed native text arms still reaches the engine as source IR', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(value: unknown): string {
    if (typeof value === "string") { return value; } else { throw new TypeError("expected text"); }
    return "unreachable";
  }`);
  const { steps } = bodyOf(lowerModule(root, file + '#run'));
  assert.deepEqual(steps.map(step => step.op), ['branch', 'return']);
  assert.deepEqual(steps[0].yes.map(step => step.op), ['return']);
  assert.deepEqual(steps[0].no.map(step => step.op), ['throw']);
  assert.equal(steps[1].value.value, 'unreachable');
});

test('literal recursive text calls preserve guarded source bodies and acquire the concrete operands', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run<Tag>(value: unknown): string {
    if (value === "retry") return run<"confirmation">("pending");
    if (value === "pending") return run<"confirmation">("ready");
    return "ready";
  }`);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [first, second, completion] = ir.functions[entry].body.steps;
  const pending = first.yes[0].value, ready = second.yes[0].value;
  assert.deepEqual(first.condition.literal, {op: 'const', type: 'text?', value: 'retry'});
  assert.deepEqual(second.condition.literal, {op: 'const', type: 'text?', value: 'pending'});
  assert.deepEqual(completion.value, {op: 'const', type: 'text?', value: 'ready'});
  assert.notEqual(pending.function, ready.function);
  for (const [call, operand] of [[pending, 'pending'], [ready, 'ready']]) {
    assert.equal(call.op, 'invoke_arguments');
    assert.deepEqual(call.arguments, [{kind: 'value', value: {
      op: 'as_wide_value', value: {op: 'const', type: 'text?', value: operand},
    }}]);
    assert.deepEqual(ir.functions[call.function].body, ir.functions[entry].body);
  }
});

test('a loose typeof comparison keeps the guard before a redundant text assertion', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(value: unknown): string {
    if (typeof value != "string") throw new TypeError("expected text");
    return value as string;
  }`);
  const { steps } = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(steps[0].condition.op, 'wide_text_test');
  assert.deepEqual(steps[0].yes, []);
  assert.equal(steps[0].no[0].op, 'throw');
  assert.deepEqual(steps[1].value, { op: 'wide_text_projection', value: { op: 'var', name: 'value' } });
});

test('an independent scalar return retains the unknown parameter slot', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, 'export function run(value: unknown): number { return 7; }');
  const { project: ir, entry } = lowerModule(root, file + '#run');
  assert.deepEqual(ir.functions[entry].params, [{ name: 'value', type: 'ts_unknown_input' }]);
  assert.deepEqual(ir.functions[entry].body, {
    op: 'widen_integer', value: { op: 'const', type: 'number', value: '7' },
  });
});

test('native text length observes the acquired parameter, including UTF-16 units', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, 'export function run(label: string): number { return label.length; }');
  assert.deepEqual(bodyOf(lowerModule(root, file + '#run')), {
    op: 'widen_integer',
    value: {op: 'value.text_utf16_length', value: {op: 'var', name: 'label'}},
  });
});

test('numeric interpolation converts the acquired number after both source arms are lowered', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, 'export function run(negative: boolean): string {\n'
    + '  const amount = negative ? -2 : 0.5;\n'
    + '  return `USD ${amount}`;\n'
    + '}');
  const [acquisition, completion] = bodyOf(lowerModule(root, file + '#run')).steps;
  assert.equal(acquisition.value.op, 'if');
  assert.deepEqual(acquisition.value.cond, {op: 'var', name: 'negative'});
  assert.equal(acquisition.value.then.value.value, '-2');
  assert.deepEqual(acquisition.value.else, {
    op: 'const', type: 'decimal', value: {digits: '5', power: -1, negative: false},
  });
  assert.deepEqual(completion.value, {
    op: 'value.text_concat',
    left: {op: 'const', type: 'text?', value: 'USD '},
    right: {op: 'value.text_from_decimal', value: {op: 'var', name: acquisition.name}},
  });
});

test('a state text length is applied after the declared state leaf is read', t => {
  const file = 'src/Page.ts';
  const root = project(t, file, `/** @N entryState */
    const state = { summary: { caption: "" } };
    /** @N componentProp Card#label.size */
    export function length(): number { return state.summary.caption.length; }`);
  const handoff = lowerScenario({scene: 'frontend-vo-consumption', root, file, name: 'length'});
  assert.deepEqual(bodyOf(handoff), {
    op: 'widen_integer',
    value: {op: 'value.text_utf16_length',
      value: {op: 'source.state_value', path: ['state', 'summary', 'caption']}},
  });
  assert.deepEqual(JSON.parse(JSON.stringify(handoff.project.entry_contexts.run.environment)), {
    state: {kind: 'state', source: file + '#state', fields: {summary: {caption: 'text'}}},
  });
});

test('standalone async vector carries both acquired replies through the return arms', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `type Reply = { count: number };
    interface Reports {
      read(): Promise<Reply>;
      total(): Promise<number>;
    }
    /** @N external */
    declare const reports: Reports;
    export async function run(flag: boolean): Promise<readonly number[]> {
      const reply = await reports.read();
      const total = await reports.total();
      if (flag) { return [reply.count, total, 1]; }
      else { return [reply.count, total, 2]; }
    }`);
  const handoff = lowerModule(root, file + '#run');
  const body = bodyOf(handoff);
  assert.equal(body.op, 'settled');
  assert.equal(body.returns, 'vector<decimal>');
  assert.deepEqual(body.steps.map(step => step.op),
    ['task_invoke', 'task_wait', 'task_invoke', 'task_wait', 'branch']);
  const [read, waitReply, total, waitTotal, branch] = body.steps;
  assert.equal(handoff.project.ports[read.port].endpoint, file + '#reports.read');
  assert.equal(handoff.project.ports[total.port].endpoint, file + '#reports.total');
  assert.deepEqual(waitReply.task, {op: 'var', name: read.name});
  assert.deepEqual(waitTotal.task, {op: 'var', name: total.name});
  assert.deepEqual(branch.condition, {op: 'var', name: 'flag'});
  for (const [arm, literal] of [[branch.yes, '1'], [branch.no, '2']]) {
    const [completion] = arm;
    assert.equal(completion.op, 'return');
    assert.equal(completion.value.op, 'value.number_vector');
    assert.deepEqual(completion.value.items, [
      {op: 'value.field', value: {op: 'var', name: waitReply.name}, name: 'count'},
      {op: 'var', name: waitTotal.name},
      {op: 'widen_integer', value: {op: 'const', type: 'number', value: literal}},
    ]);
  }
});

test('a numeric record key preserves its spelling and both possible receivers', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(flag: boolean): number {
    return (flag ? {"16": 4} : {"16": 9})[0x10];
  }`);
  const body = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(body.op, 'value.field');
  assert.equal(body.name, '16');
  assert.equal(body.value.op, 'if');
  assert.deepEqual(body.value.cond, {op: 'var', name: 'flag'});
  for (const [record, literal] of [[body.value.then, '4'], [body.value.else, '9']]) {
    assert.equal(record.op, 'value.data_record');
    assert.deepEqual(record.parts, [{kind: 'field', name: '16',
      value: {op: 'widen_integer', value: {op: 'const', type: 'number', value: literal}}}]);
  }
});

test('a record binding hands off its source fallback before any arm is selected', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(hasLabel: boolean, raw: string): string {
    const row: { label?: string } = hasLabel ? {label: "ready"} : {};
    const {label = raw.trim()} = row;
    return label;
  }`);
  const {steps} = bodyOf(lowerModule(root, file + '#run'));
  assert.deepEqual(steps.map(step => step.op), ['let', 'let', 'let', 'return']);
  assert.equal(steps[0].value.op, 'if');
  assert.equal(steps[0].value.then.op, 'value.data_record');
  assert.deepEqual(steps[0].value.else, {op: 'value.data_record', parts: []});
  assert.deepEqual(steps[1].value, {op: 'var', name: steps[0].name});
  const {op, name, value, fallback} = steps[2].value;
  assert.equal(op, 'value.field_with_default');
  assert.equal(name, 'label');
  assert.deepEqual(value, {op: 'var', name: steps[1].name});
  assert.equal(fallback.op, 'source.unavailable_call');
  assert.equal(fallback.target, 'raw.trim');
  assert.deepEqual(steps[3].value, {op: 'var', name: steps[2].name});
});

test('a source event local and its shorthand field have separate execution slots', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `/** @N entryState */
    const counter = {count: 0};
    export function run(): void {
      const observed_0 = 7;
      const row = {observed_0};
      counter.count = row.observed_0;
    }`);
  const {steps} = bodyOf(lowerModule(root, file + '#run'));
  assert.deepEqual(steps.map(step => step.op), ['let', 'let', 'let', 'write_state', 'return']);
  const [source, field, row, write] = steps;
  assert.equal(source.name, 'observed_0');
  assert.notEqual(field.name, source.name);
  assert.deepEqual(field.value, {op: 'var', name: source.name});
  assert.equal(row.value.op, 'construct_record');
  assert.deepEqual(row.value.arguments, [{op: 'var', name: field.name}]);
  assert.deepEqual(row.value.field_arguments, [['observed_0', 0]]);
  assert.deepEqual(write.target, ['counter', 'count']);
  assert.deepEqual(write.value, {op: 'object_field', object: {op: 'var', name: row.name},
    field: 'observed_0', returns: 'decimal'});
});

test('event calls share their source helper but keep their resolved value domains', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `function keep<T>(value: T): T { return value; }
    function consume<T>(value: T): void {}
    /** @N entryState */
    const counter = {count: 0, label: ""};
    export function run(): void {
      const count = keep(4);
      consume<boolean>(true);
      counter.count = count;
      counter.label = keep<string>("ready");
    }`);
  const handoff = lowerModule(root, file + '#run');
  const {steps} = bodyOf(handoff);
  assert.deepEqual(steps.map(step => step.op), ['let', 'invoke_discard', 'write_state', 'write_state', 'return']);
  const [count, consume, writeCount, writeText] = steps;
  const numeric = handoff.project.functions[count.value.function];
  const text = handoff.project.functions[writeText.value.function];
  const discarded = handoff.project.functions[consume.call.function];
  assert.deepEqual([numeric.params[0].type, numeric.returns], ['decimal', 'decimal']);
  assert.deepEqual([text.params[0].type, text.returns], ['text?', 'text?']);
  assert.deepEqual([discarded.params[0].type, discarded.returns], ['bool', 'unit']);
  assert.equal(numeric.origin.excerpt, text.origin.excerpt);
  assert.deepEqual(consume.call.args, [{op: 'const', type: 'bool', value: true}]);
  assert.deepEqual(writeCount.value, {op: 'var', name: count.name});
});

test('an event write keeps the nullable source record and guards the member acquisition', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `/** @N entryState */
    const counter = { count: 0 };
    type Input = { units: number };
    export async function write(input: Input | null): Promise<void> {
      counter.count = input?.units ?? 0;
    }`);
  const handoff = lowerScenario({scene: 'frontend-vo-production', root, file, name: 'write'});
  const {entry, project: ir} = handoff;
  assert.deepEqual(ir.entry_contexts[entry].parameters.input, {position: 0, type: 'Input?'});
  assert.deepEqual(ir.functions[entry].params, [{name: 'input', type: 'record<units:decimal>'}]);
  const [write] = bodyOf(handoff).steps;
  assert.deepEqual(write.target, ['counter', 'count']);
  assert.equal(write.op, 'write_state');
  assert.deepEqual(write.value.cond, {op: 'reference_present', value: {op: 'var', name: 'input'}});
  assert.deepEqual(write.value.then, {op: 'value.field', name: 'units', value: {op: 'var', name: 'input'}});
  assert.deepEqual(write.value.else, {op: 'widen_integer', value: {op: 'const', type: 'number', value: '0'}});
});

test('an event passes the original decimal directive and its numeric destination to IR', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `/** @N entryState */
    const state = {total: 0};
    export async function onLoad(): Promise<void> {
      let total: number;
      /* @normalizer-ir total = round(1.125, 2, HALF_EVEN) */
      state.total = total;
    }`);
  const [directive, write] =
    bodyOf(lowerScenario({scene: 'frontend-vo-production', root, file, name: 'onLoad'})).steps;
  assert.equal(directive.op, 'local_ir');
  assert.equal(directive.source.text.trim(), 'total = round(1.125, 2, HALF_EVEN)');
  assert.equal(directive.source.location, file + ':5');
  assert.equal(directive.source.numeric_destination, true);
  assert.deepEqual(write, {op: 'write_state', target: ['state', 'total'], value: {op: 'var', name: 'total'}});
});

test('an event port keeps the declared exception identity in its serialized handoff', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `class __proto__ extends Error {}
    interface Reader {
      /** @N rejects __proto__ */
      read(): Promise<number>;
    }
    /** @N external */
    declare const reader: Reader;
    /** @N entryState */
    const state = {total: 0};
    export async function onLoad(): Promise<void> {
      const total = await reader.read();
      state.total = total;
    }`);
  const {project: ir} = lowerScenario({
    scene: 'frontend-vo-production', root, file, name: 'onLoad',
  });
  const snapshot = JSON.parse(JSON.stringify(ir));
  assert.equal(Object.hasOwn(snapshot.exceptions, '__proto__'), true);
  assert.equal(snapshot.exceptions['__proto__'], 'unit');
  assert.deepEqual(Object.values(snapshot.ports)[0].throws, ['__proto__']);
});

test('event property updates retain acquired values and guard the next write', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `/** @N entryState */
    const counter = {count: 0, label: ""};
    export function run(): void {
      counter.label += "x";
      counter.count ??= 4;
      const row = {label: ""};
      row.label ||= "ready";
      counter.label = row.label;
    }`);
  const {steps} = bodyOf(lowerModule(root, file + '#run'));
  assert.deepEqual(steps.map(step => step.op),
    ['write_state', 'let', 'guarded', 'let', 'let', 'guarded', 'write_state', 'return']);
  const [append, count, guard, oldLabel, row, update, write] = steps;
  assert.deepEqual(append.value, {op: 'value.text_concat',
    left: {op: 'source.state_value', path: ['counter', 'label']},
    right: {op: 'const', type: 'text?', value: 'x'}});
  assert.deepEqual(count.value, {op: 'source.state_value', path: ['counter', 'count']});
  assert.deepEqual(guard.condition, {op: 'const', type: 'bool', value: false});
  assert.deepEqual(guard.body[0].target, ['counter', 'count']);
  assert.equal(row.value.op, 'construct_record');
  assert.deepEqual(row.value.arguments, [{op: 'var', name: oldLabel.name}]);
  assert.deepEqual(row.value.field_arguments, [['label', 0]]);
  const object = {op: 'var', name: row.name};
  const label = {op: 'object_field', object, field: 'label', returns: 'text?'};
  assert.deepEqual(update.condition, {op: 'value.text_equal', left: label,
    right: {op: 'const', type: 'text?', value: ''}});
  assert.deepEqual(update.body, [{op: 'store_object_field', object, field: 'label',
    value: {op: 'const', type: 'text?', value: 'ready'}}]);
  assert.deepEqual(write.target, ['counter', 'label']);
  assert.deepEqual(write.value, label);
});

test('an event return void evaluates its operand after preceding effects', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `/** @N entryState */
    const counter = {count: 0};
    export function run(): void {
      counter.count = 3;
      return void counter.count;
    }`);
  const {steps} = bodyOf(lowerModule(root, file + '#run'));
  assert.deepEqual(steps.map(step => step.op), ['write_state', 'discard', 'return']);
  assert.deepEqual(steps[1].value, {op: 'source.state_value', path: ['counter', 'count']});
  assert.deepEqual(steps[2].value, {op: 'const', type: 'unit', value: null});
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
  // A checked number result remains an exact operation in IR; the
  // frontend must not evaluate it or infer an integer-only return type.
  assert.equal(body.steps[0].value.returns, 'decimal');
  assert.equal(body.steps[1].value.op, 'exact_decimal_binary');
  assert.equal(body.steps[1].value.operator, 'Add');
});

test('a literal module binding keeps its value through shorthand despite a local shadow', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `let state = 1;
    function unrelated(): void { let state = 2; state++; }
    export function run(state: number): number { return state; }
    export function total(value: number): number {
      const row = {state};
      return run(value) + row.state;
    }`);
  const {project: ir, entry} = lowerModule(root, file + '#total');
  const [row, completion] = ir.functions[entry].body.steps;
  assert.deepEqual(row.value.parts, [{kind: 'field', name: 'state',
    value: {op: 'widen_integer', value: {op: 'const', type: 'number', value: '1'}}}]);
  const helper = ir.functions[completion.value.left.function];
  assert.equal(helper.body.op, 'var');
  assert.equal(helper.body.name, helper.params[0].name);
});

test('a literal module binding with a later source write is rejected', t => {
  const file = 'src/Entry.ts';
  const writes = ['state += 2;', 'state++;', '({state} = {state: 2});',
    '([state] = [2]);', '(state as number) = 2;', 'for (state of [2]) {}'];
  for (const write of writes) {
    const root = project(t, file, `let state = 1;
      function change(): void { ${write} }
      export function run(): number { return state; }`);
    assert.throws(() => lowerModule(root, file + '#run'), /module binding has a write after initialization/, write);
  }
});

test('standalone admission keeps an observable module initializer outside literal bindings', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `import * as N from '@normalizer/stdlib';
    let startedAt = N.currentTimeMillis();
    export function run(): number { return startedAt; }`);
  assert.throws(() => lowerModule(root, file + '#run'), /standalone scalar modules require closed function declarations/);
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

test('literal tuple destructuring acquires all slots before selecting a return value', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `import * as N from '@normalizer/stdlib';
    type Reading = [boolean, number, number];
    export function run(flag: boolean): number {
      const [first, second]: Reading = [flag, 4, N.currentTimeMillis()];
      return first ? second : 0;
    }`);
  const {steps} = bodyOf(lowerModule(root, file + '#run'));
  assert.deepEqual(steps.map(step => step.op), ['let', 'let', 'let', 'return']);
  const [condition, result, clock, completion] = steps;
  assert.deepEqual(condition.value, {op: 'var', name: 'flag'});
  assert.equal(result.value.value.value, '4');
  assert.deepEqual(clock.value.value, {op: 'source.clock'});
  assert.deepEqual(completion.value.cond, {op: 'var', name: condition.name});
  assert.deepEqual(completion.value.then, {op: 'var', name: result.name});
  assert.equal(completion.value.else.value.value, '0');
});

test('tuple helper acquires arguments and hands off both return plans', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `function unrelated(value: boolean): boolean { return !value; }
  type Reply = { ok: boolean, weight: number };
  type Receipt = [error: string | undefined, result?: Reply, ...trace: number[]];
  function receipt(failed: boolean): Receipt {
    const handled = failed;
    if (handled) return ["offline"];
    return [undefined, { "ok": true, weight: -0.25 }, 9007199254740993];
  }
  export function run(failed: boolean, detailed: boolean): number {
    const [error, result, ...trace] = receipt(failed && detailed);
    return failed === detailed && error === undefined && result?.ok ? trace.length : 0;
  }`);
  const body = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(body.op, 'action');
  const [acquire, finish] = body.steps;
  assert.equal(acquire.op, 'let');
  const failed = { op: 'var', name: 'failed' };
  const detailed = { op: 'var', name: 'detailed' };
  assert.deepEqual(acquire.value, {
    op: 'if', cond: failed, then: detailed, else: { op: 'const', type: 'bool', value: false },
  });
  assert.equal(finish.op, 'return');
  assert.equal(finish.value.op, 'value.observe_tuple');
  assert.deepEqual(finish.value.body.cond.cond.cond, { op: 'eq', left: failed, right: detailed });
  const captured = finish.value.tuple;
  assert.equal(captured.kind, 'bind');
  assert.deepEqual(captured.value, { op: 'var', name: acquire.name });
  const tuple = captured.body;
  assert.equal(tuple.kind, 'branch');
  assert.deepEqual(tuple.cond, { op: 'var', name: captured.name });
  assert.notEqual(captured.name, acquire.name);
  assert.equal(tuple.yes.kind, 'literal');
  assert.equal(tuple.no.kind, 'literal');
  assert.equal(tuple.no.items.length, 3);
  assert.deepEqual(Object.entries(tuple.no.items[1].fields), [
    ['ok', true], ['weight', { type: 'decimal', value: { digits: '25', power: -2, negative: true } }],
  ]);
  assert.deepEqual(tuple.no.items[2], { kind: 'number', value: { type: 'number', value: '9007199254740993' } });
});

test('a tuple slot can reference an acquired Boolean and a binding can supply a default', t => {
  const file = 'src/Available.ts';
  const root = project(t, file, `type Result = [flag?: boolean];
    function read(undefined: boolean): Result { return [undefined]; }
    export function run(flag: boolean): number {
      const [present = "fallback"] = read(flag);
      return present ? 1 : 0;
    }`);
  const [argument, ret] = bodyOf(lowerModule(root, file + '#run')).steps;
  assert.deepEqual(ret.value.tuple.items, [{ kind: 'bound_boolean', name: argument.name }]);
  assert.deepEqual(ret.value.defaults, [{ kind: 'text', value: 'fallback' }]);
});

test('a narrowed tuple field stays in the taken arm of a short circuit', t => {
  const file = 'src/Ready.ts';
  const root = project(t, file, `type Reply = ["" | { ready: boolean }];
    function read(empty: boolean): Reply { if (empty) return [""]; return [{ ready: true }]; }
    export function run(empty: boolean): number {
      const [reply] = read(empty);
      return reply && reply.ready ? 1 : 0;
    }`);
  const { observations, body } = bodyOf(lowerModule(root, file + '#run')).steps.at(-1).value;
  const [slot, field] = observations;
  assert.equal(slot.kind, 'slot_truth');
  assert.equal(field.field, 'ready');
  assert.deepEqual(body.cond, {
    op: 'if', cond: { op: 'var', name: slot.name }, then: { op: 'var', name: field.name },
    else: { op: 'const', type: 'bool', value: false },
  });
});

test('tuple rest conditions use the acquired tail length', t => {
  const file = 'src/Tail.ts';
  const root = project(t, file, `type Receipt = [string, ...string[]];
    function send(): Receipt { return ["status", "trace"]; }
    export function run(): number {
      const [status, ...tail] = send();
      return tail?.length && tail.length > 1 ? tail.length : 0;
    }`);
  const { observations, body } = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(observations.length, 1);
  const [length] = observations;
  assert.equal(length.kind, 'rest_length');
  assert.equal(length.from, 1);
  for (const [test, bound] of [[body.cond.cond, '0'], [body.cond.then, '1']]) {
    assert.equal(test.operator, 'Gt');
    assert.deepEqual(test.left, { op: 'var', name: length.name });
    assert.deepEqual(test.right, { op: 'const', type: 'number', value: bound });
  }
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

test('optional invocation of a required external method keeps its single call and wait', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `interface Reader { read(): Promise<number>; }
    /** @N external */
    declare const reader: Reader;
    export async function load(): Promise<void> {
      const value = await reader.read?.();
    }`);
  const {project: ir, entry} = lowerScenario({scene: 'frontend-vo-production', root, file, name: 'load'});
  const steps = ir.functions[entry].body.steps;
  assert.deepEqual(steps.map(step => step.op), ['task_invoke', 'task_wait', 'return']);
  assert.equal(ir.ports[steps[0].port].endpoint, file + '#reader.read');
  assert.deepEqual(steps[1].task, {op: 'var', name: steps[0].name});
});

test('an event port acquires the operands of a closed spread in source order', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `interface Reader { read(first: number, second: number, third: number): Promise<number>; }
    /** @N external */
    declare const reader: Reader;
    export async function load(first: number, third: number): Promise<void> {
      const result = await reader.read(...([first, ...([2, third] as const)] as const));
    }`);
  const handoff = lowerScenario({scene: 'frontend-vo-production', root, file, name: 'load'});
  const [call, wait] = bodyOf(handoff).steps;
  assert.equal(call.op, 'task_invoke');
  assert.deepEqual(call.args, [
    {op: 'var', name: 'first'},
    {op: 'widen_integer', value: {op: 'const', type: 'number', value: '2'}},
    {op: 'var', name: 'third'},
  ]);
  assert.deepEqual(wait.task, {op: 'var', name: call.name});
});

test('a detached event port acquires the operands of a closed spread in source order', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `interface Writer { send(first: number, second: number, third: number): Promise<void>; }
    /** @N external */
    declare const writer: Writer;
    async function publish(): Promise<void> {
      await writer.send(...([9, ...([2, 5] as const)] as const));
    }
    export function load(): void { void publish(); }`);
  const handoff = lowerScenario({scene: 'frontend-vo-production', root, file, name: 'load'});
  const [call] = bodyOf(handoff).steps;
  assert.equal(call.op, 'start_detached');
  assert.equal(handoff.project.ports[call.port].endpoint, file + '#writer.send');
  assert.deepEqual(call.args, ['9', '2', '5'].map(value => ({
    op: 'widen_integer', value: {op: 'const', type: 'number', value},
  })));
});

test('an inherited generic event port uses the receiver’s instantiated signature', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `interface Base<T> { read(value: T): Promise<T>; }
    interface Reader extends Base<number> {}
    /** @N external */
    declare const reader: Reader;
    export async function load(value: number): Promise<void> {
      const result = await reader.read(value);
    }`);
  const {project: ir, entry} = lowerScenario({scene: 'frontend-vo-production', root, file, name: 'load'});
  const [call, wait] = ir.functions[entry].body.steps;
  assert.equal(call.op, 'task_invoke');
  assert.deepEqual(call.args, [{op: 'var', name: 'value'}]);
  assert.deepEqual(ir.ports[call.port].params, [{name: 'value', type: 'decimal'}]);
  assert.equal(ir.ports[call.port].returns, 'decimal');
  assert.equal(ir.ports[call.port].endpoint, file + '#reader.read');
  assert.deepEqual(wait.task, {op: 'var', name: call.name});
});

test('an immutable task alias reuses the original request for both waits', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `interface Reader { read(): Promise<number>; }
    /** @N external */
    declare const reader: Reader;
    export async function load(): Promise<void> {
      const task = reader.read();
      const alias = (task);
      const first = await alias;
      const second = await task;
    }`);
  const handoff = lowerScenario({scene: 'frontend-vo-production', root, file, name: 'load'});
  const steps = bodyOf(handoff).steps;
  assert.deepEqual(steps.map(step => step.op), ['task_invoke', 'task_wait', 'task_wait', 'return']);
  assert.deepEqual(steps[1].task, {op: 'var', name: steps[0].name});
  assert.deepEqual(steps[2].task, steps[1].task);
});

test('shared event receipt records cross the handoff by name', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `type Leaf = { count: number };
    type Pair = { left: Leaf; right: Leaf };
    type Quote = { left: Pair; right: Pair };
    interface Reader { read(): Promise<Quote>; scan(): Promise<Quote[]>; }
    /** @N external */
    declare const reader: Reader;
    /** @N entryState */
    const view = {total: 0};
    export async function load(): Promise<void> {
      const quote = await reader.read();
      const batch = await reader.scan();
      view.total = 1;
    }`);
  const {project: ir, entry} = lowerScenario({scene: 'frontend-vo-production', root, file, name: 'load'});
  const [read, scan] = ir.functions[entry].body.steps.filter(step => step.op === 'task_invoke');
  assert.deepEqual(ir.ports[read.port].returns, {record: 'Quote', vector_depth: 0});
  assert.deepEqual(ir.ports[scan.port].returns, {record: 'Quote', vector_depth: 1});
  assert.deepEqual(JSON.parse(JSON.stringify(ir.entry_contexts[entry].types)), {
    Leaf: {fields: {count: 'number'}},
    Pair: {fields: {left: 'Leaf', right: 'Leaf'}},
    Quote: {fields: {left: 'Pair', right: 'Pair'}},
  });
});

test('optional invocation retains the callable acquisition, lazy argument and fallback', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `function select(): ((value: string) => number) | null { return null; }
  export function run(text: string): number { return select()?.(text.trim()) ?? 2; }`);
  const body = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(body.op, 'optional_closure');
  assert.equal(body.callee.op, 'invoke_arguments');
  assert.equal(body.arguments.length, 1);
  assert.equal(body.arguments[0].value.op, 'source.unavailable_call');
  assert.equal(body.arguments[0].value.target, 'text.trim');
  assert.deepEqual(body.fallback, {
    op: 'widen_integer', value: {op: 'const', type: 'number', value: '2'},
  });
});

test('optional text spread retains its place and the callback marks only unread trailing formals', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `function suffix(): string { return "last"; }
    function select(): ((...items: string[]) => string) | null {
      return (first: string, unused: string) => first;
    }
    export function run(text: string): string {
      return select()?.("prefix", ...text, suffix()) ?? "absent";
    }`);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const call = ir.functions[entry].body;
  assert.equal(call.op, 'optional_closure');
  assert.deepEqual(call.arguments.map(argument => argument.kind), ['value', 'spread_text', 'value']);
  assert.deepEqual(call.arguments[1].value, {op: 'var', name: 'text'});
  assert.equal(call.arguments[2].value.op, 'invoke_arguments');
  const closure = ir.functions[call.callee.function].body;
  assert.equal(closure.arity, 2);
  assert.equal(closure.unused_tail, 1);
  const selected = ir.functions[closure.function];
  assert.deepEqual(selected.body, {op: 'var', name: selected.params[0].name});
});

test('an optional invocation keeps a nullable numeric callback result distinct from its fallback', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `function choose(present: boolean, found: boolean): (() => number | null) | null {
    return present ? () => found ? 0 : null : null;
  }
  export function run(present: boolean, found: boolean): number { return choose(present, found)?.() ?? 9; }`);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const body = ir.functions[entry].body;
  const factory = ir.functions[body.callee.function].body;
  const closure = ir.functions[factory.then.function];
  assert.equal(body.op, 'optional_closure');
  assert.equal(body.returns, 'decimal');
  assert.deepEqual(body.fallback, {op: 'widen_integer', value: {op: 'const', type: 'number', value: '9'}});
  assert.equal(closure.returns, 'ts_unknown_input');
  assert.equal(closure.body.op, 'if');
  assert.deepEqual(closure.body.then, {op: 'as_wide_value',
    value: {op: 'widen_integer', value: {op: 'const', type: 'number', value: '0'}}});
  assert.deepEqual(closure.body.else, {op: 'as_wide_value', value: {op: 'const', type: 'text?', value: null}});
});

test('optional numeric member access keeps receiver and field absence separate', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `interface Box { amount: number | null }
    type MaybeBox = Box | null;
    export function run(box: MaybeBox): number { return box?.amount ?? 7; }`);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  assert.deepEqual(ir.functions[entry].params, [{name: 'box', type: 'record<amount:decimal?>'}]);
  assert.equal(ir.entry_contexts[entry].parameters.box.type, 'Box?');
  assert.equal(ir.entry_contexts[entry].types.Box.fields.amount, 'number?');
  const [receiver, completion] = ir.functions[entry].body.steps;
  assert.deepEqual(receiver.value, {op: 'var', name: 'box'});
  const acquired = {op: 'var', name: receiver.name};
  assert.equal(completion.value.op, 'value.decimal_null_fallback');
  assert.deepEqual(completion.value.value, {
    op: 'if',
    cond: {op: 'reference_present', value: acquired},
    then: {op: 'value.field', value: acquired, name: 'amount'},
    else: {op: 'const', type: 'decimal?', value: null},
  });
  assert.deepEqual(completion.value.fallback, {op: 'widen_integer', value: {op: 'const', type: 'number', value: '7'}});
});

test('VO keeps task start order and two waits on a task handle declared with let', t => {
  const file = 'src/Page.ts';
  const root = project(t, file, `interface Counter { read(): Promise<number>; }
  /** @N external */
  declare const counter: Counter;
  /** @N entryState */
  const view = { first: 0, second: 0 };
  export async function load(): Promise<void> {
    let pending = counter.read();
    const first = await pending;
    view.first = first;
    const second = await pending;
    view.second = second;
  }`);
  const body = bodyOf(lowerScenario({ scene: 'frontend-vo-production', root, file, name: 'load' }));
  const [call, first, writeFirst, second, writeSecond] = body.steps;
  assert.deepEqual(body.steps.slice(0, 5).map(step => step.op),
    ['task_invoke', 'task_wait', 'write_state', 'task_wait', 'write_state']);
  assert.equal(body.steps.filter(step => step.op === 'task_invoke').length, 1);
  assert.deepEqual(first.task, { op: 'var', name: call.name });
  assert.deepEqual(second.task, first.task);
  assert.deepEqual(writeFirst.value, { op: 'var', name: first.name });
  assert.deepEqual(writeSecond.value, { op: 'var', name: second.name });
});

test('VO links an awaited local async body and uses its value in the following write', t => {
  const file = 'src/Page.ts';
  const root = project(t, file, `
    /** @N entryState */
    const view = { amount: 0 };
    async function amount(value: number): Promise<number> { return value; }
    export async function load(input: number): Promise<void> {
      const ready = await amount(input);
      view.amount = ready;
    }`);
  const {project: ir, entry} = lowerScenario({ scene: 'frontend-vo-production', root, file, name: 'load' });
  const [bound, write] = ir.functions[entry].body.steps;
  assert.deepEqual(ir.ports, {});
  assert.equal(bound.op, 'let');
  assert.equal(bound.value.op, 'invoke');
  assert.deepEqual(bound.value.args, [{op: 'var', name: 'input'}]);
  const helper = ir.functions[bound.value.function];
  assert.equal(helper.returns, 'decimal');
  assert.deepEqual(helper.body.steps, [{op: 'return', value: {op: 'var', name: helper.params[0].name}}]);
  assert.equal(write.op, 'write_state');
  assert.deepEqual(write.value, {op: 'var', name: bound.name});
});

test('a discarded local async result acquires the call argument in the caller frame', t => {
  const file = 'src/Page.ts';
  const root = project(t, file, `
    /** @N entryState */
    const view = { amount: 0 };
    function prepare(input: number): number { return input + 1; }
    async function send(amount: number): Promise<number> { return amount; }
    export function load(input: number): void {
      const unused = send(prepare(input));
      void send(input);
      view.amount = input;
    }`);
  const {project: ir, entry} = lowerScenario({scene: 'frontend-vo-production', root, file, name: 'load'});
  assert.deepEqual(ir.ports, {});
  const [acquire, start, acquireDiscarded, discard, write] = ir.functions[entry].body.steps;
  assert.equal(acquire.op, 'let');
  assert.equal(acquire.value.op, 'invoke');
  assert.deepEqual(acquire.value.args, [{op: 'var', name: 'input'}]);
  assert.equal(start.op, 'invoke_detached');
  assert.deepEqual(start.args, [acquire.name]);
  assert.notEqual(start.function, acquire.value.function);
  assert.equal(acquireDiscarded.op, 'let');
  assert.deepEqual(acquireDiscarded.value, {op: 'var', name: 'input'});
  assert.deepEqual(discard, {op: 'invoke_detached', function: start.function, args: [acquireDiscarded.name]});
  assert.equal(write.op, 'write_state');
});

test('the final await in a local async body retains its bound ordinary call', t => {
  const file = 'src/Page.ts';
  const root = project(t, file, `
    function consume<T>(value: T): void {}
    async function run(input: number): Promise<void> { await consume<number>(input); }
    export function load(input: number): void { void run(input); }
  `);
  const {project: ir, entry} = lowerScenario({scene: 'frontend-vo-production', root, file, name: 'load'});
  assert.deepEqual(ir.ports, {});
  const [acquire, start] = ir.functions[entry].body.steps;
  assert.deepEqual(start.args, [acquire.name]);
  const outer = ir.functions[start.function];
  const [discard] = outer.body.steps;
  assert.equal(discard.op, 'discard');
  assert.equal(discard.value.op, 'invoke');
  assert.deepEqual(discard.value.args, [{op: 'var', name: outer.params[0].name}]);
  assert.equal(ir.functions[discard.value.function].returns, 'unit');
});

test('a scalar module preserves an unobserved async call and returns its original input', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    async function inner(value: number): Promise<number> { return value + 1; }
    export function run(value: number): number {
      const unused = inner(value);
      return value;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [acquire, invoke, result] = ir.functions[entry].body.steps;
  assert.deepEqual(acquire.value, {op: 'var', name: 'value'});
  assert.equal(invoke.op, 'invoke_detached');
  assert.deepEqual(invoke.args, [acquire.name]);
  assert.equal(ir.functions[invoke.function].returns, 'decimal');
  assert.deepEqual(result, {op: 'return', value: {op: 'var', name: 'value'}});
});

test('a scalar entry waits for a bound local async call even when its value is unused', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    async function inner(value: number): Promise<number> { return value + 1; }
    export async function run(value: number): Promise<number> {
      const unused = await inner(value);
      return value;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [bound, result] = ir.functions[entry].body.steps;
  assert.equal(bound.op, 'let');
  assert.equal(bound.value.op, 'invoke_arguments');
  assert.deepEqual(bound.value.arguments, [{kind: 'value', value: {op: 'var', name: 'value'}}]);
  assert.equal(ir.functions[bound.value.function].returns, 'decimal');
  assert.deepEqual(result, {op: 'return', value: {op: 'var', name: 'value'}});
  assert.deepEqual(Object.keys(ir.ports ?? {}), []);
});

test('a receiver getter reads its acquired field in a separate call frame', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    export const controller = {
      offset: 7,
      get adjusted(): number { return this.offset + 1; },
      read(value: number): number { return this.adjusted + value; },
    } as const;
  `);
  const {project: ir, entry} = lowerModule(root, file + '#controller.read');
  const [initialize, result] = ir.functions[entry].body.steps;
  assert.equal(initialize.op, 'let');
  const getter = result.value.left;
  assert.equal(getter.op, 'invoke');
  assert.deepEqual(getter.args, [{op: 'var', name: initialize.name}]);
  const body = ir.functions[getter.function].body;
  assert.deepEqual(body.left, {op: 'var', name: initialize.name});
  assert.deepEqual(result.value.right, {op: 'var', name: 'value'});
});

test('two receiver initializers retain separate calls to one pure helper', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    function offset(value: number): number { return value + 1; }
    export const controller = {
      left: offset(2),
      right: offset(4),
      read(value: number): number { return this.left + this.right + value; },
    } as const;
  `);
  const {steps} = bodyOf(lowerModule(root, file + '#controller.read'));
  const [left, right, result] = steps;
  assert.deepEqual(steps.map(step => step.op), ['let', 'let', 'return']);
  for (const [binding, value] of [[left, '2'], [right, '4']]) {
    assert.equal(binding.value.op, 'invoke_arguments');
    assert.deepEqual(binding.value.arguments, [
      {kind: 'value', value: {op: 'widen_integer', value: {op: 'const', type: 'number', value}}},
    ]);
  }
  assert.equal(left.value.function, right.value.function);
  assert.notEqual(left.name, right.name);
  assert.deepEqual(result.value.left.left, {op: 'var', name: left.name});
  assert.deepEqual(result.value.left.right, {op: 'var', name: right.name});
});

test('a data-class parameter reads the incoming field rather than its initializer', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `class Box { units = 0; }
    export function run(input: Box): number { return input.units; }`);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  assert.deepEqual(ir.functions[entry].params, [{name: 'input', type: 'record<units:decimal>'}]);
  assert.equal(ir.entry_contexts[entry].parameters.input.type, 'Box');
  assert.deepEqual(ir.functions[entry].body,
    {op: 'value.field', value: {op: 'var', name: 'input'}, name: 'units'});
});

test('receiver startup reads the acquired field of an earlier module object', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    export const previous = { amount: 7 } as const;
    export const controller = {
      amount: previous["amount"],
      total(value: number): number { return this.amount + value; },
    } as const;
  `);
  const {project: ir, entry} = lowerModule(root, file + '#controller.total');
  const [initialize, read, result] = ir.functions[entry].body.steps;
  assert.equal(initialize.op, 'let');
  assert.deepEqual(read.value, {op: 'var', name: initialize.name});
  assert.deepEqual(result.value.left, {op: 'var', name: read.name});
});

test('a local method call selects the actual record field before invoking a linked helper', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    import { add } from "./helper";
    export function run(input: number): number {
      const calculator = { add(value: number): number { return add(value) + 2; } };
      return calculator.add(input);
    }
  `);
  writeFileSync(join(root, 'src/helper.ts'), 'export function add(value: number): number { return value + 1; }');
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [record, result] = ir.functions[entry].body.steps;
  assert.equal(record.value.op, 'value.data_record');
  const [method] = record.value.parts;
  assert.equal(method.name, 'add');
  assert.equal(method.value.op, 'allocate_closure');
  assert.equal(result.value.op, 'invoke_closure');
  assert.deepEqual(result.value.callee, {op: 'value.field', value: {op: 'var', name: record.name}, name: 'add'});
  assert.deepEqual(result.value.arguments, [{kind: 'value', value: {op: 'var', name: 'input'}}]);
  const frame = ir.functions[method.value.function];
  const imported = frame.body.left;
  assert.equal(imported.op, 'invoke_arguments');
  assert.match(ir.functions[imported.function].origin.excerpt, /return value \+ 1/);
});

test('an aliased input stays the receiver of its unavailable source method', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    export function run(input: { read(): number }): number {
      const first = input;
      const second = first;
      return second.read();
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [first, second, result] = ir.functions[entry].body.steps;
  assert.deepEqual(first.value, {op: 'var', name: 'input'});
  assert.deepEqual(second.value, {op: 'var', name: first.name});
  assert.equal(result.value.op, 'source.unavailable_call');
  assert.equal(result.value.target, 'second.read');
  assert.deepEqual(result.value.operands, [{op: 'var', name: second.name}]);
});

test('event IR retains unavailable input methods at their respective source statements', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    type Input = { label: string | null; read(): number; use(value: number): void };
    /** @N entryState */
    const state = { count: 0 };
    export function run(input: Input, expected: number): void {
      input.use(expected);
      state.count = input.read();
    }`);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  assert.deepEqual(ir.entry_contexts[entry].open_references, ['input']);
  assert.deepEqual(ir.functions[entry].params[0], {name: 'input', type: 'ts_unknown_input'});
  assert.deepEqual(ir.ports, {});
  const [call, write] = ir.functions[entry].body.steps;
  assert.equal(call.op, 'discard');
  assert.equal(call.value.op, 'source.unavailable_call');
  assert.equal(call.value.target, 'input.use');
  assert.deepEqual(call.value.operands, [{op: 'var', name: 'input'}, {op: 'var', name: 'expected'}]);
  assert.equal(write.op, 'write_state');
  assert.equal(write.value.op, 'source.unavailable_call');
  assert.equal(write.value.target, 'input.read');
});

test('an unused lexical function reference does not execute the function body', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    /** @N entryState */
    const state = { count: 0 };
    function fail(): number { throw "not called"; }
    export function run(): void {
      const unused = fail;
      state.count = 5;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  assert.deepEqual(Object.keys(ir.functions), [entry]);
  assert.deepEqual(ir.functions[entry].body.steps.map(step => step.op), ['write_state', 'return']);
});

test('an event helper updates the same local record acquired by its caller', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    type Row = { units: number };
    /** @N entryState */
    const state = { count: 0 };
    function update(row: Row): void { row.units += 2; }
    export function run(): void {
      const row = { units: 5 };
      const alias = row;
      update(alias);
      state.count = row.units;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [acquired, record, alias, call, publish] = ir.functions[entry].body.steps;
  const row = {op: 'var', name: record.name};
  assert.equal(record.value.op, 'construct_record');
  assert.deepEqual(record.value.arguments, [{op: 'var', name: acquired.name}]);
  assert.deepEqual(alias.value, row);
  assert.deepEqual(call.call.args, [{op: 'var', name: alias.name}]);
  const helper = ir.functions[call.call.function];
  assert.equal(helper.params[0].type, 'ref?');
  assert.equal(helper.body.steps[0].op, 'store_object_field');
  assert.deepEqual(helper.body.steps[0].object, {op: 'var', name: helper.params[0].name});
  assert.deepEqual(publish.value, {op: 'object_field', object: row, field: 'units', returns: 'decimal'});
});

test('an unused event helper result still constructs its record in the called frame', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    type Row = { units: number };
    /** @N entryState */
    const state = { count: 0 };
    function units(): number { state.count = 3; return 4; }
    function read(): Row { return { units: units() }; }
    export function run(): void {
      const unused = read();
      state.count = 8;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [call, write] = ir.functions[entry].body.steps;
  assert.equal(call.op, 'let');
  assert.equal(call.value.op, 'invoke');
  const read = ir.functions[call.value.function];
  assert.equal(read.returns, 'ref?');
  const [acquired, returned] = read.body.steps;
  assert.equal(acquired.value.op, 'invoke');
  assert.equal(ir.functions[acquired.value.function].body.steps[0].op, 'write_state');
  assert.equal(returned.op, 'return');
  assert.equal(returned.value.op, 'construct_record');
  assert.deepEqual(returned.value.arguments, [{op: 'var', name: acquired.name}]);
  assert.deepEqual(returned.value.field_arguments, [['units', 0]]);
  assert.equal(write.op, 'write_state');
});

test('an event helper returns the original local record to the caller', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    type Row = { units: number };
    /** @N entryState */
    const state = { count: 0 };
    function read(input: number): Row {
      const record = { units: input };
      return record;
    }
    export function run(input: number): void {
      const record = read(input);
      const alias = record;
      alias.units = 4;
      state.count = record.units;
      state.count = read(input).units;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [record, alias, update, publish, direct] = ir.functions[entry].body.steps;
  const helper = ir.functions[record.value.function];
  assert.equal(helper.returns, 'ref?');
  const [, allocation, returned] = helper.body.steps;
  assert.equal(allocation.value.op, 'construct_record');
  assert.deepEqual(returned, {op: 'return', value: {op: 'var', name: allocation.name}});
  assert.deepEqual(alias.value, {op: 'var', name: record.name});
  assert.equal(update.op, 'store_object_field');
  assert.deepEqual(update.object, {op: 'var', name: alias.name});
  assert.deepEqual(publish.value, {op: 'object_field', object: {op: 'var', name: record.name}, field: 'units', returns: 'decimal'});
  assert.deepEqual(direct.value, {op: 'object_field', object: record.value, field: 'units', returns: 'decimal'});
});

test('event destructuring keeps even unused literal fields before the extracted binding', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    /** @N entryState */
    const state = { count: 0 };
    function fail(): number { throw "first field"; }
    export function run(input: number): void {
      const { units: count }: { unused: number; units: number } = { unused: fail(), units: input };
      state.count = count;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [unused, selected, binding, write] = ir.functions[entry].body.steps;
  assert.equal(unused.value.op, 'invoke');
  assert.match(ir.functions[unused.value.function].origin.excerpt, /throw "first field"/);
  assert.deepEqual(selected.value, {op: 'var', name: 'input'});
  assert.deepEqual(binding, {op: 'let', name: 'count', value: {op: 'var', name: selected.name}});
  assert.deepEqual(write, {op: 'write_state', target: ['state', 'count'], value: {op: 'var', name: 'count'}});
});

test('a conditional state receiver selects its own old value before the compound write', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    /** @N entryState */
    const draft = { ready: false, units: 0 };
    /** @N entryState */
    const reserve = { units: 0 };
    export function run(input: number): void {
      (draft.ready ? draft : reserve).units += input;
      draft.ready = false;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [select, finish] = ir.functions[entry].body.steps;
  assert.deepEqual(select.condition, {op: 'source.state_value', path: ['draft', 'ready']});
  for (const [arm, root] of [[select.yes, 'draft'], [select.no, 'reserve']]) {
    const [write] = arm;
    assert.deepEqual(write.target, [root, 'units']);
    assert.deepEqual(write.value.left, {op: 'source.state_value', path: [root, 'units']});
    assert.deepEqual(write.value.right, {op: 'var', name: 'input'});
  }
  assert.deepEqual(finish.target, ['draft', 'ready']);
});

test('a nested event state field receives the acquired input reference', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    type Input = { units: number };
    /** @N entryState */
    const state = { inner: { units: 0 }, count: 0 };
    export function run(input: Input): void {
      state.inner = input;
      input.units = 7;
      state.count = state.inner.units;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  assert.deepEqual(ir.functions[entry].params, [{name: 'input', type: 'ref?'}]);
  assert.deepEqual(ir.entry_contexts[entry].parameters.input, {position: 0, type: 'Input'});
  const [replace, mutate, publish] = ir.functions[entry].body.steps;
  const input = {op: 'var', name: 'input'};
  assert.deepEqual(replace, {op: 'write_state', target: ['state', 'inner'], value: input});
  assert.equal(mutate.op, 'store_object_field');
  assert.deepEqual(mutate.object, input);
  assert.deepEqual(publish.value, {op: 'source.state_value', path: ['state', 'inner', 'units']});
});

test('a counted event loop retains its setup, test, update and original write', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `
    /** @N entryState */
    const state = { count: 0 };
    export function run(): void {
      for (let i = 0; i < 2; i++) { state.count = i; }
      state.count = 9;
    }
  `);
  const {project: ir, entry} = lowerModule(root, file + '#run');
  const [loop, after] = ir.functions[entry].body.steps;
  assert.equal(loop.op, 'bounded_loop');
  assert.equal(loop.max_iterations, 2);
  const [setup] = loop.setup;
  const [update] = loop.update;
  const counter = {op: 'var', name: setup.name};
  assert.equal(setup.op, 'let');
  assert.equal(loop.condition.operator, 'Lt');
  assert.deepEqual(loop.condition.left, counter);
  assert.equal(update.op, 'assign_local');
  assert.equal(update.name, setup.name);
  assert.equal(update.value.operator, 'Add');
  assert.deepEqual(update.value.left, counter);
  assert.deepEqual(loop.body, [{op: 'write_state', target: ['state', 'count'], value: counter}]);
  assert.equal(after.op, 'write_state');
});

test('a returned closure keeps separate capture and invocation slots in the optional call', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `function select(seed: number): ((arg: number) => number) | null {
    return (arg: number) => seed - arg;
  }
  export function run(seed: number, value: number): number {
    return select(seed)?.(value) ?? 2;
  }`);
  const handoff = lowerModule(root, file + '#run');
  const body = bodyOf(handoff);
  assert.equal(body.op, 'optional_closure');
  assert.equal(body.callee.op, 'invoke_arguments');
  assert.deepEqual(body.callee.arguments, [{kind: 'value', value: {op: 'var', name: 'seed'}}]);
  assert.deepEqual(body.arguments, [{kind: 'value', value: {op: 'var', name: 'value'}}]);
  assert.deepEqual(body.fallback, {
    op: 'widen_integer', value: {op: 'const', type: 'number', value: '2'},
  });
  const select = handoff.project.functions[body.callee.function];
  assert.equal(select.body.op, 'allocate_closure');
  assert.equal(select.body.arity, 1);
  assert.deepEqual(select.body.captures, [{op: 'var', name: select.params[0].name}]);
  const closure = handoff.project.functions[select.body.function];
  const [capture, argument] = closure.params;
  assert.equal(closure.params.length, 2);
  assert.notEqual(capture.name, argument.name);
  assert.equal(capture.type, 'decimal');
  assert.equal(argument.type, 'decimal');
  assert.equal(closure.body.op, 'exact_decimal_binary');
  assert.equal(closure.body.operator, 'Sub');
  assert.deepEqual(closure.body.left, {op: 'var', name: capture.name});
  assert.deepEqual(closure.body.right, {op: 'var', name: argument.name});
});

test('a conditionally returned callback preserves its source selection in IR', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `function select(enabled: boolean, seed: number): ((arg: number) => number) | null {
    return enabled ? (arg: number) => seed - arg : null;
  }
  export function run(enabled: boolean, seed: number, value: number): number {
    return select(enabled, seed)?.(value) ?? 2;
  }`);
  const handoff = lowerModule(root, file + '#run');
  const consumer = bodyOf(handoff);
  assert.equal(consumer.op, 'optional_closure');
  const producer = handoff.project.functions[consumer.callee.function];
  assert.equal(producer.body.op, 'if');
  assert.deepEqual(producer.body.cond, {op: 'var', name: producer.params[0].name});
  assert.equal(producer.body.then.op, 'allocate_closure');
  assert.deepEqual(producer.body.else, {op: 'const', type: 'ref?', value: null});
  assert.deepEqual(consumer.arguments, [{kind: 'value', value: {op: 'var', name: 'value'}}]);
});

test('native Boolean text concatenation leaves both acquisitions in source order', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `function flag(text: string): boolean { return text === 'yes'; }
  export function run(raw: string): string { return raw.trim() + flag(raw); }`);
  const body = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(body.op, 'value.text_concat');
  assert.equal(body.left.op, 'source.unavailable_call');
  assert.equal(body.left.target, 'raw.trim');
  assert.equal(body.right.op, 'if');
  assert.equal(body.right.cond.op, 'invoke_arguments');
  assert.deepEqual(body.right.then, {op: 'const', type: 'text?', value: 'true'});
  assert.deepEqual(body.right.else, {op: 'const', type: 'text?', value: 'false'});
});

test('native template keeps each nested expression once, in its source position', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, [
    'export function run(raw: string): string {',
    '  return `[${raw.trim()}|${false}]`;',
    '}',
  ].join('\n'));
  const body = bodyOf(lowerModule(root, file + '#run'));
  const flattened = node => node.op === 'value.text_concat'
    ? [...flattened(node.left), ...flattened(node.right)] : [node];
  const [head, text, middle, flag, tail] = flattened(body);
  assert.deepEqual(flattened(body).map(node => node.op), ['const', 'source.unavailable_call', 'const', 'if', 'const']);
  assert.equal(head.value, '[');
  assert.equal(text.target, 'raw.trim');
  assert.equal(middle.value, '|');
  assert.deepEqual(flag.cond, {op: 'const', type: 'bool', value: false});
  assert.deepEqual(flag.then, {op: 'const', type: 'text?', value: 'true'});
  assert.deepEqual(flag.else, {op: 'const', type: 'text?', value: 'false'});
  assert.equal(tail.value, ']');
});

test('nullable template operands are handed off once in their acquired order', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, [
    'export function run(nullable: string | null, raw: string): string {',
    '  return `${nullable}${raw.trim()}`;',
    '}',
  ].join('\n'));
  const body = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(body.op, 'value.text_concat');
  assert.deepEqual(body.left, {op: 'text_concat_displaying_null',
    left: {op: 'const', type: 'text?', value: ''}, right: {op: 'var', name: 'nullable'}});
  assert.equal(body.right.op, 'source.unavailable_call');
  assert.equal(body.right.target, 'raw.trim');
});

test('checked TypeScript throw keeps the original message expression in shared IR', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(invalid: boolean, reason: string): number {
    if (invalid) throw new TypeError("bad:" + reason);
    return 7;
  }`);
  const lowered = lowerModule(root, file + '#run');
  assert.deepEqual(lowered.project.exceptions, { TypeError: 'text' });
  const body = bodyOf(lowered);
  assert.equal(body.op, 'action');
  assert.deepEqual(body.steps.map(action => action.op), ['branch', 'return']);
  const [branch] = body.steps;
  assert.deepEqual(branch.condition, { op: 'var', name: 'invalid' });
  assert.deepEqual(branch.no, []);
  const [rejection] = branch.yes;
  assert.equal(rejection.op, 'throw');
  assert.equal(rejection.class, 'TypeError');
  assert.equal(rejection.payload.op, 'value.text_concat');
  assert.deepEqual(rejection.payload.left, { op: 'const', type: 'text?', value: 'bad:' });
  assert.deepEqual(rejection.payload.right, { op: 'var', name: 'reason' });
});

test('a discarded scalar expression keeps the reached call and its operator in IR', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(text: string): string {
    text.trim() + "!";
    return text;
  }`);
  const body = bodyOf(lowerModule(root, file + '#run'));
  assert.equal(body.op, 'action');
  assert.deepEqual(body.steps.map(action => action.op), ['discard', 'return']);
  const [discard] = body.steps;
  assert.equal(discard.value.op, 'value.text_concat');
  assert.equal(discard.value.left.op, 'source.unavailable_call');
  assert.equal(discard.value.left.target, 'text.trim');
});

test('local helper retains its own branch, message operand, and return in a separate IR frame', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `function checked(value: number, reason: string): number {
    if (value === 0) throw new TypeError(reason);
    return value;
  }
  export function run(value: number, reason: string): number {
    checked(value, reason) + 1;
    return value;
  }`);
  const lowered = lowerModule(root, file + '#run');
  const body = bodyOf(lowered);
  const [discard] = body.steps;
  assert.equal(discard.op, 'discard');
  assert.equal(discard.value.left.op, 'invoke_arguments');
  const invoked = lowered.project.functions[discard.value.left.function];
  assert.equal(invoked.body.op, 'action');
  assert.deepEqual(invoked.body.steps.map(item => item.op), ['branch', 'return']);
  const [branch] = invoked.body.steps;
  assert.equal(branch.yes[0].op, 'throw');
  assert.deepEqual(branch.yes[0].payload, { op: 'var', name: invoked.params[1].name });
  assert.deepEqual(invoked.body.steps[1].value, { op: 'var', name: invoked.params[0].name });
});

test('a direct local closure keeps captures separate from ordered arguments', t => {
  const file = 'src/Entry.ts';
  const root = project(t, file, `export function run(seed: number, value: number): number {
    const apply = (first: number, second: number) => seed + first - second;
    return apply(value, 4);
  }`);
  const handoff = lowerModule(root, file + '#run');
  const {steps} = bodyOf(handoff);
  const allocation = steps[0].value;
  const call = steps[1].value;
  assert.equal(allocation.op, 'allocate_closure');
  assert.equal(allocation.arity, 2);
  assert.ok(allocation.captures.some(capture => capture.op === 'var' && capture.name === 'seed'));
  assert.equal(call.op, 'invoke_closure');
  assert.deepEqual(call.callee, {op: 'var', name: steps[0].name});
  assert.deepEqual(call.arguments, [
    {kind: 'value', value: {op: 'var', name: 'value'}},
    {kind: 'value', value: {op: 'widen_integer', value: {op: 'const', type: 'number', value: '4'}}},
  ]);
});
