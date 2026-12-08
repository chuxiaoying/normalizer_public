import { panic } from "../diagnostics/internal.mjs";
// Keep a single source-linked event carrier, shared by scenario and module CLI paths.
import { eventScalarTypes, readModuleEvent } from './module-event.mjs';

export function eventContract(modulePath, moduleText, name, physicalPath, options) {
  const event = readModuleEvent(modulePath, moduleText, name, physicalPath, options);
  const entry = 'run';
  function kernelType(domain, seen = new Set()) {
    if (domain.endsWith('[]')) return `vector<${kernelType(domain.slice(0, -2), seen)}>`;
    if (Object.hasOwn(eventScalarTypes, domain)) return eventScalarTypes[domain];
    const present = domain.endsWith(' | undefined') && domain.slice(0, -' | undefined'.length);
    if (present) return `union<${kernelType(present, seen)}|undefined>`;
    const name = domain.endsWith('?') ? domain.slice(0, -1) : domain;
    const record = event.types[name];
    if (!record || seen.has(name)) panic.unexpected("[盲点暴力改写] JSB module-event-project:14:36:14:120");
    const next = new Set(seen).add(name);
    const fields = Object.entries(record.fields).map(([key, type]) =>
      key + (record.optional_fields?.includes(key) ? '?' : '') + ':' + kernelType(type, next));
    return `record<${fields.join(',')}>`;
  }
  const helperType = domain => domain === 'ref?' ? domain : kernelType(domain);
  const functions = Object.fromEntries(Array.from(event.helpers, ([key, helper]) => {
    const params = helper.formals.map(({name, type}) => ({name, type: helperType(type)}));
    const returns = helperType(helper.returns);
    return [key, {
      params, returns, origin: {path: 'Prepared.ts', excerpt: helper.excerpt},
      body: {op: 'action', returns, steps: helper.steps},
    }];
  }));
  const ports = {};
  const exceptions = Object.create(null), externalResults = {};
  function portType(domain) {
    const name = domain.replace(/(?:\[\])+$/, '');
    if (!Object.hasOwn(event.types, name)) return kernelType(domain);
    return {record: name, vector_depth: (domain.length - name.length) / 2};
  }
  for (const port of event.ports) {
    ports[port.id] = {
      endpoint: port.endpoint, effect: port.effect, heap_effect: 'none', argument_observation: 'immutable_value',
      params: port.params.map(({name, type}) => ({name, type: portType(type)})),
      returns: portType(port.returns), throws: port.throws,
      origin: {path: 'Prepared.ts', excerpt: port.excerpt},
    };
    externalResults[port.id] = port.returns;
    for (const type of port.throws) exceptions[type] = 'unit';
  }
  const returns = kernelType(event.returns);
  return {
    schema: 'normalizer.kernel-input/1', entries: [entry], exceptions, ports,
    entry_contexts: {[entry]: {
      function: event.function, returns: event.returns, parameters: event.parameters,
      ...(event.openReferences.length && {open_references: event.openReferences}),
      types: event.types, environment: event.environment, dense_state_numbers: true,
      external_results: externalResults,
    }},
    functions: {...functions, run: {
      params: Object.entries(event.parameters)
        .sort(([, a], [, b]) => a.position - b.position)
        .map(([name, p]) => ({name, type: event.borrowedInputs.has(name) ? 'ref?'
          : event.openReferences.includes(name) ? 'ts_unknown_input' : kernelType(p.type)})),
      returns,
      origin: {path: 'Prepared.ts', excerpt: event.excerpt},
      body: {op: event.synchronous ? 'action' : 'settled', returns, steps: event.steps}}},
  };
}
