import { DiagnosticFailure, expectValue, panic } from '../diagnostics/internal.mjs';
import { readSourceText } from '../frontend/source-text.mjs';
// Compile a synchronous component projection to the shared symbolic kernel.
// Each binding denotes a read of a plain field during this render observation.
import { extname } from 'node:path';
import { eventContract } from '../frontend/module-event-project.mjs';
import { readModuleProjection, retainStateField } from '../frontend/module-projection.mjs';
import { projectSources } from '../frontend/project-source.mjs';
import { lowerRoundScale } from '../frontend/standard-library.mjs';
import { projectTypeScriptOptions } from '../frontend/typed-module.mjs';
import { frontendScenario } from './registry.mjs';

const carriers = {
  bool: 'bool', text: 'text?', 'text?': 'text?', number: 'decimal', void: 'unit',
};

function compileProjection(projection) {
  const reads = new Set();
  const bindings = new Map();
  const environment = Object.create(null);

  const union = projection.domains.length > 1
    ? {name: projection.domains.join(' | '), returns: 'union<' + projection.domains.map(domain => carriers[domain]).join('|') + '>'}
    : undefined;
  function widen(value) {
    if (value.type === union.name) return value;
    return { type: union.name, body: {op: 'widen_union', value: value.body, returns: union.returns} };
  }

  function textLength(value) {
    return {type: 'number', body: {
      op: 'widen_integer', value: {op: 'value.text_utf16_length', value},
    }};
  }

  function read(target) {
    const [binding, ...fields] = target;
    const alias = bindings.get(binding);
    const statePath = [...(alias?.statePath ?? ((alias) == null ? undefined : panic.unexpected("coverage blind spot: d299060b0:tools/scenarios/module-project.mjs:29:53")) ?? [binding]), ...fields];
    const [root, ...path] = statePath;
    const key = JSON.stringify(statePath);
    const state = projection.states.get(root);
    if (!state) throw new Error(`SCENARIO_MODULE_INPUT: projection read has no declared state root: ${root}`);
    let type = state.fields;
    for (const [index, name] of path.entries()) {
      // A scalar's native members are expressions, outside the declared state path.
      if (typeof type === 'string') {
        if (type === 'text' && name === 'length' && index === path.length - 1)
          return textLength(read(target.slice(0, -1)).body);
        return panic.unexpected("coverage blind spot: 76f87b862:tools/scenarios/module-project.mjs:40:16");
      }
      type = type[name];
    }
    if (type && typeof type === 'object' && type.optional !== true) return { statePath, fields: type };
    if (!reads.has(key)) {
      reads.add(key);
      retainStateField(environment, root, path, state.source, type);
    }
    if (type?.optional === true) {
      return {type: type.type, optionalStatePath: statePath,
        body: {op: 'source.state_value', path: statePath}};
    }
    return { type, body: { op: 'source.state_value', path: statePath } };
  }

  function unsupported(text) { panic.unexpected("coverage blind spot: 76f87b862:tools/scenarios/module-project.mjs:52:30"); }

  function emptyText(body) {
    return {op: 'value.text_equal', left: body, right: {op: 'const', type: 'text?', value: ''}};
  }

  function compile(expr) {
    if (expr.op === 'official-call' && expr.name === 'multiply') {
      const [left, right] = expr.args.map(compile);
      return {type: 'number', body: {op: 'exact_decimal_binary', operator: 'Mul',
        left: left.body, right: right.body}};
    }
    if (expr.op === 'official-call' && expr.name === 'round') {
      return {type: 'number', body: {op: 'decimal_round', value: compile(expr.args[0]).body,
        scale: lowerRoundScale(expr.scale, condition => compile(condition).body), mode: expr.mode}};
    }
    if (expr.op === 'has-state-field') {
      const record = compile(expr.record);
      if (!record.statePath || !Object.hasOwn(record.fields, expr.key)) {
        throw new DiagnosticFailure('NORM-SCENARIO-INPUT',
          'projection key presence needs a member of the declared state record',
          {location: projection.function});
      }
      const field = record.fields[expr.key];
      if (field?.optional !== true) {
        return {type: 'bool', body: {op: 'const', type: 'bool', value: true}};
      }
      const [root, ...path] = record.statePath;
      retainStateField(environment, root, [...path, expr.key], projection.states.get(root).source, field);
      return {type: 'bool', body: {op: 'source.state_has_field', path: [...record.statePath, expr.key]}};
    }
    if (expr.op === 'read') {
      const [name, member] = expr.target;
      const binding = bindings.get(name);
      if (expr.target.length === 2 && member === 'length' && binding?.type === 'text')
        return textLength({op: 'var', name: binding.name});
      return read(expr.target);
    }
    if (expr.op === 'var') {
      const binding = bindings.get(expr.name);
      if (binding?.statePath) return read([expr.name]);
      if (binding) return { type: binding.type, body: { op: 'var', name: binding.name } };
      if (projection.states.has(expr.name)) return read([expr.name]);
      panic.unexpected("coverage blind spot: scenarios/module-project.mjs:53:70");
    }
    if (expr.op === 'literal') {
      if (expr.type === 'number') {
        const body = expr.decimal
          ? { op: 'const', type: 'decimal', value: expr.decimal }
          : { op: 'widen_integer', value: { op: 'const', type: 'number', value: expr.value } };
        return { type: 'number', body };
      }
      const type = { boolean: 'bool', string: 'text' }[expr.type];
      if (type) {
        return { type, body: { op: 'const', type: carriers[type], value: expr.value } };
      }
    }
    if (expr.op === 'boolean-not') {
      return compile({op: 'select', condition: expr.operand,
        whenTrue: {op: 'literal', type: 'boolean', value: false},
        whenFalse: {op: 'literal', type: 'boolean', value: true}});
    }
    if (expr.op === 'binary' && expr.operator === '??') {
      const lhs = compile(expr.left);
      if (!lhs.optionalStatePath && ['bool', 'number', 'text'].includes(lhs.type)) return lhs;
      const rhs = compile(expr.right);
      if (lhs.type === 'text?' && rhs.type === 'text') {
        return {type: 'text', body: {op: 'value.text_null_fallback', value: lhs.body, fallback: rhs.body}};
      }
      if (!lhs.optionalStatePath || !carriers[rhs.type] || ![rhs.type, rhs.type + ' | undefined'].includes(lhs.type))
        panic.unexpected("[盲点暴力改写] JSB module-project:116:9:116:80");
      // A present optional field may still contain undefined. A missing
      // key never performs this property access.
      const useMember = lhs.type === rhs.type ? lhs.body : {
        op: 'if', cond: {op: 'value.is_undefined', value: lhs.body},
        then: rhs.body, else: {op: 'narrow_defined', value: lhs.body, returns: carriers[rhs.type]},
      };
      return {type: rhs.type, body: {op: 'if',
        cond: {op: 'source.state_has_field', path: lhs.optionalStatePath},
        then: useMember, else: rhs.body}};
    }
    if (expr.op === 'binary' && ['&&', '||'].includes(expr.operator)) {
      const lhs = compile(expr.left), rhs = compile(expr.right);
      if (expr.operator === '||' && lhs.type === 'number' && rhs.type === 'number') {
        const zero = compile({op: 'literal', type: 'number', value: '0'});
        const empty = {op: 'exact_decimal_binary', operator: 'Eq', left: lhs.body, right: zero.body};
        return {type: 'number', body: {op: 'if', cond: empty, then: rhs.body, else: lhs.body}};
      }
      if (expr.operator === '||' && lhs.type === 'text' && rhs.type === 'text') {
        return {type: 'text', body: {op: 'if', cond: emptyText(lhs.body), then: rhs.body, else: lhs.body}};
      }
      if (lhs.type !== 'bool' || rhs.type !== 'bool') { panic.unexpected("coverage blind spot: 76f87b862:tools/scenarios/module-project.mjs:90:55"); }
      return {type: 'bool', body: {op: expr.operator === '&&' ? 'and' : 'or', left: lhs.body, right: rhs.body}};
    }
    if (expr.op === 'binary' && ['===', '!=='].includes(expr.operator)) {
      const lhs = compile(expr.left), rhs = compile(expr.right);
      const operands = {left: lhs.body, right: rhs.body};
      const negate = expr.operator === '!==';
      const equality = lhs.type === 'number' && rhs.type === 'number' ? {op: 'exact_decimal_binary', operator: 'Eq'}
        : lhs.type === 'bool' && rhs.type === 'bool' ? {op: 'eq'}
        : [lhs.type, rhs.type].every(type => type === 'text' || type === 'text?') ? {op: 'value.text_equal'}
        : panic.unexpected("[盲点暴力改写] JSB module-project:144:9:144:76");
      const equal = {...equality, ...operands};
      return {type: 'bool', body: negate ? {op: 'not', value: equal} : equal};
    }
    if (expr.op === 'select') {
      const test = compile(expr.condition), yes = compile(expr.whenTrue), no = compile(expr.whenFalse);
      let cond = test.type === 'bool' ? test.body : test.type === 'text'
        ? {op: 'not', value: emptyText(test.body)}
        : undefined;
      if (test.type === 'number') {
        const zero = compile({op: 'literal', type: 'number', value: '0'});
        cond = {op: 'exact_decimal_binary', operator: 'Ne', left: test.body, right: zero.body};
      }
      if (cond && yes.type && yes.type === no.type) {
        return { type: yes.type, body: { op: 'if', cond, then: yes.body, else: no.body } };
      }
      if (cond && union && [yes, no].every(value =>
        projection.domains.includes(value.type) || value.type === union.name)) {
        return {type: union.name, body: {op: 'if', cond, then: widen(yes).body, else: widen(no).body}};
      }
      panic.unexpected("[盲点暴力改写] JSB module-project:163:remaining");
    }
    return panic.unexpected("coverage blind spot: 76f87b862:tools/scenarios/module-project.mjs:118:12");
  }

  const steps = [];
  for (const local of projection.locals) {
    const value = compile(local.value);
    if (value.statePath) {
      // The projection contract admits plain immutable records for the duration
      // of this observation. An alias retains the original field's E source.
      bindings.set(local.name, value);
      continue;
    }
    const { type, body } = value;
    const name = `projection_${bindings.size}`;
    steps.push({ op: 'let', name, value: body });
    bindings.set(local.name, { type, name, body });
  }
  let returned = compile(projection.expression);
  if (union && projection.domains.includes(returned.type)) returned = widen(returned);
  let record;
  let value = returned.body;
  if (returned.statePath) {
    record = projection.recordResult();
    const [root, ...path] = returned.statePath;
    retainStateField(environment, root, path, projection.states.get(root).source, returned.fields);
    value = {op: 'source.state_value', path: returned.statePath};
  } else if (!returned.type || !Object.hasOwn(carriers, returned.type) && returned.type !== union?.name) { panic.unexpected("coverage blind spot: 76f87b862:tools/scenarios/module-project.mjs:143:73"); }
  const returns = record ? 'ref?' : returned.type === union?.name ? union.returns : carriers[returned.type];
  const body = steps.length
    ? { op: 'action', returns, steps: [...steps, { op: 'return', value }] }
    : value;
  return { type: record?.name ?? returned.type, types: record?.types, returns, body, environment };
}

function projectionContract(modulePath, moduleText, name, _physicalPath, compilerOptions) {
  const projection = readModuleProjection(modulePath, moduleText, name, compilerOptions);
  const { type, types, returns, body, environment } = compileProjection(projection);
  const entry = 'run';
  const project = {
    schema: 'normalizer.kernel-input/1',
    entries: [entry],
    entry_contexts: { [entry]: {
      function: projection.function, returns: type, parameters: {}, types, environment, dense_state_numbers: true,
    } },
    functions: { run: {
      params: [], returns,
      origin: { path: 'Prepared.ts', excerpt: projection.excerpt }, body,
    } },
  };
  return project;
}

export function lowerScenario({ scene, root, file, name }) {
  const build = {event: eventContract, projection: projectionContract}[frontendScenario(scene)];
  const isTypeScript = path => extname(path) === '.ts' && !path.endsWith('.d.ts');
  if (!build) panic.unreachable('dispatched scenario has no adapter: ' + scene);
  if (!isTypeScript(file)) throw new Error('SCENARIO_MODULE_INPUT: scenario requires a prepared executable .ts entry');
  const module = projectSources(root)(file);
  if (!isTypeScript(module.path)) throw new Error('SCENARIO_MODULE_INPUT: scenario entry must resolve to an executable .ts file');
  const moduleText = readSourceText(module.path, module.name);
  const project = build(module.name, moduleText, name, module.declared, projectTypeScriptOptions(root));
  const [entry] = project.entries;
  return {entry, project, origins: [['Prepared.ts', moduleText]]};
}
