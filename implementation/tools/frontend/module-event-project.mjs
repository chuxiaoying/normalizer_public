// Keep a single source-linked event carrier, shared by scenario and module CLI paths.
import { readModuleEvent } from './module-event.mjs';

const carriers = {
  bool: ['boolean', 'bool'], text: ['String', 'text?'],
  number: ['int', 'number'], void: ['void', 'unit'],
};

export function eventContract(modulePath, moduleText, name, physicalPath, options) {
  const event = readModuleEvent(modulePath, moduleText, name, physicalPath, options);
  const entry = 'run';
  function kernelType(domain, seen = new Set(), denseNumbers = event.synchronous) {
    if (domain.endsWith('[]')) return `vector<${kernelType(domain.slice(0, -2), seen, denseNumbers)}>`;
    if (domain === 'number' && denseNumbers) return 'decimal';
    if (Object.hasOwn(carriers, domain)) return carriers[domain][1];
    const record = event.types[domain];
    if (!record || seen.has(domain)) throw new Error(`SCENARIO_MODULE_INPUT: unknown or recursive entry type ${domain}`);
    const next = new Set(seen).add(domain);
    const fields = Object.entries(record.fields).map(([key, type]) => key + ':' + kernelType(type, next, denseNumbers));
    return `record<${fields.join(',')}>`;
  }
  const functions = Object.fromEntries(Array.from(event.helpers, ([key, helper]) => [key, {
    params: helper.formals.map(({name, type}) => ({name, type: kernelType(type)})),
    returns: kernelType(helper.returns),
    origin: {path: 'Prepared.ts', excerpt: helper.excerpt},
    body: {op: 'action', returns: kernelType(helper.returns), steps: helper.steps},
  }]));
  const ports = {};
  const exceptions = {}, externalResults = {};
  // Synchronous event calls admit only zero-argument void ports. Keep
  // the separate settled-port type handoff unchanged in this route.
  const portType = domain => kernelType(domain, new Set(), false);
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
  return {
    schema: 'normalizer.kernel-input/1', entries: [entry], exceptions, ports,
    entry_contexts: {[entry]: {
      function: event.function, returns: 'void', parameters: event.parameters,
      types: event.types, environment: event.environment, dense_state_numbers: event.synchronous,
      external_results: externalResults,
    }},
    functions: {...functions, run: {
      params: event.synchronous ? Object.entries(event.parameters)
        .sort(([, a], [, b]) => a.position - b.position)
        .map(([name, p]) => ({name, type: kernelType(p.type)})) : [],
      returns: 'unit',
      origin: {path: 'Prepared.ts', excerpt: `function ${name}`},
      body: {op: event.synchronous ? 'action' : 'settled', returns: 'unit', steps: event.steps}}},
  };
}
