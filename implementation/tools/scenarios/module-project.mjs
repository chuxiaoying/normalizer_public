import { panic } from '../diagnostics/internal.mjs';
import { readSourceText } from '../frontend/source-text.mjs';
// Compile a synchronous component projection to the shared symbolic kernel.
// Each binding denotes a read of a plain field during this render observation.
import { extname } from 'node:path';
import { eventContract } from '../frontend/module-event-project.mjs';
import { readModuleProjection } from '../frontend/module-projection.mjs';
import { projectSources } from '../frontend/project-source.mjs';
import { frontendScenario } from './registry.mjs';

const carriers = {
  bool: ['boolean', 'bool'], text: ['String', 'text?'], 'text?': ['String', 'text?'],
  number: ['int', 'number'], void: ['void', 'unit'],
};

function compileProjection(projection) {
  const reads = new Map();
  const bindings = new Map();
  const environment = Object.create(null);

  function read(target) {
    const [binding, ...fields] = target;
    const alias = bindings.get(binding);
    if (alias && !alias.statePath) {
      throw new Error(`SCENARIO_MODULE_INPUT: projection property read needs a record binding: ${binding}`);
    }
    const statePath = [...(alias?.statePath ?? [binding]), ...fields];
    const [root, ...path] = statePath;
    const key = JSON.stringify(statePath);
    const label = path.reduce((prefix, part) =>
      /^[A-Za-z_$][A-Za-z0-9_$]*$/.test(part) ? prefix + '.' + part : prefix + '[' + JSON.stringify(part) + ']', root);
    const state = projection.states.get(root);
    if (!state) throw new Error(`SCENARIO_MODULE_INPUT: projection read has no declared state root: ${root}`);
    let type = state.fields;
    for (const name of path) {
      if (!type || typeof type !== 'object' || !Object.hasOwn(type, name)) throw new Error(`SCENARIO_MODULE_INPUT: missing type for ${label}`);
      type = type[name];
    }
    if (typeof type === 'object') return { statePath };
    if (!reads.has(key)) {
      reads.set(key, { name: `state_${reads.size}`, path: ['E', root, ...path], type });
      environment[root] ??= { kind: 'state', source: state.source, fields: Object.create(null) };
      let fields = environment[root].fields;
      for (const name of path.slice(0, -1)) fields = fields[name] ??= Object.create(null);
      fields[path.at(-1)] = type;
    }
    return { type, body: { op: 'source.state_value', path: statePath } };
  }

  function compile(expr) {
    if (expr.op === 'read') return read(expr.target);
    if (expr.op === 'var') {
      const binding = bindings.get(expr.name);
      if (binding?.statePath) return read([expr.name]);
      if (binding) return { type: binding.type, body: { op: 'var', name: binding.name } };
      if (projection.states.has(expr.name)) return read([expr.name]);
      throw new Error(`SCENARIO_MODULE_INPUT: unbound projection local ${expr.name}`);
    }
    if (expr.op === 'literal') {
      const type = { number: 'number', boolean: 'bool', string: 'text' }[expr.type];
      if (type) {
        return { type, body: { op: 'const', type: carriers[type][1], value: expr.value } };
      }
    }
    if (expr.op === 'binary' && ['&&', '||'].includes(expr.operator)) {
      const lhs = compile(expr.left), rhs = compile(expr.right);
      if (lhs.type !== 'bool' || rhs.type !== 'bool') {
        throw new Error('SCENARIO_MODULE_INPUT: projection logical operation requires both operands to be Boolean');
      }
      return {type: 'bool', body: {op: expr.operator === '&&' ? 'and' : 'or', left: lhs.body, right: rhs.body}};
    }
    if (expr.op === 'select') {
      const test = compile(expr.condition), yes = compile(expr.whenTrue), no = compile(expr.whenFalse);
      const cond = test.type === 'bool' ? test.body : test.type === 'text'
        ? {op: 'not', value: {op: 'value.text_equal', left: test.body, right: {op: 'const', type: 'text?', value: ''}}}
        : undefined;
      if (cond && yes.type && yes.type === no.type) {
        return { type: yes.type, body: { op: 'if', cond, then: yes.body, else: no.body } };
      }
      throw new Error('SCENARIO_MODULE_INPUT: projection selection needs a supported guard and branches of the same supported scalar type');
    }
    throw new Error(`SCENARIO_MODULE_INPUT: unsupported projection expression: ${expr.text ?? expr.op}`);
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
    bindings.set(local.name, { type, name });
  }
  const returned = compile(projection.expression);
  if (!returned.type || !Object.hasOwn(carriers, returned.type)) {
    throw new Error('SCENARIO_MODULE_INPUT: projection result requires a supported scalar value');
  }
  const body = steps.length
    ? { op: 'action', returns: carriers[returned.type][1], steps: [...steps, { op: 'return', value: returned.body }] }
    : returned.body;
  return { type: returned.type, body, environment };
}

function projectionContract(modulePath, moduleText, name) {
  const projection = readModuleProjection(modulePath, moduleText, name);
  const { type, body, environment } = compileProjection(projection);
  const returns = carriers[type][1];
  const entry = 'run';
  const project = {
    schema: 'normalizer.kernel-input/1',
    entries: [entry],
    entry_contexts: { [entry]: {
      function: projection.function, returns: type, parameters: {}, environment,
    } },
    functions: { run: {
      params: [], returns,
      origin: { path: 'Prepared.ts', excerpt: `function ${name}` }, body,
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
  const project = build(module.name, moduleText, name, module.declared);
  const [entry] = project.entries;
  return {entry, project, origins: [['Prepared.ts', moduleText]]};
}
