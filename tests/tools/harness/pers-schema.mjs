import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import Ajv2020 from '../../../implementation/tools/frontend/node_modules/ajv/dist/2020.js';
import YAML from '../../../implementation/tools/frontend/node_modules/yaml/dist/index.js';

const schemas = [
  '../../../implementation/contracts/pers/schema.yaml',
  '../../../design/pers-schema.yaml',
];
const ajv = new Ajv2020({ allErrors: true, keywords: ['x-enums'] });
const validators = new Map();
for (const path of schemas) {
  const schema = YAML.parse(readFileSync(new URL(path, import.meta.url), 'utf8'));
  validators.set(schema.$id, ajv.compile(schema));
}

const legacyScalars = new Set(['number', 'money', 'date', 'bool', 'text', 'void', 'map<text,text>']);

const nativeTypes = new Set(['number', 'money', 'date', 'instant', 'bool', 'text', 'bytes', 'tuple', 'null', 'undefined', 'unknown']);

const identifier = String.raw`[$_\p{ID_Start}\p{Sc}\p{Pc}][$\p{ID_Continue}\p{Sc}\p{Pc}\u200C\u200D]*`;
const qualified = identifier + '(?:\\.' + identifier + ')*';
const sqlTarget = new RegExp('^(?:INSERT INTO|DELETE FROM|UPDATE)\\s+(' + qualified + ')(?=\\s|\\(|$)', 'u');
const quotedText = String.raw`"(?:[^"\\]|\\[\s\S])*"`;
const scopedReference = new RegExp(
  quotedText + String.raw`|'(?:[^']|'')*'|(?<![.$\p{ID_Continue}\p{Sc}\p{Pc}])([PE])(?:\[(` +
  quotedText + ')\\]|\\.(' + qualified + '))', 'gu');
const booleanGuard = new RegExp('^(?:(NOT)\\s*\\(\\s*)?(' + qualified + ')(?:\\s*\\))?$', 'u');

// Runtime publication proves exhaustiveness using its typed terminal
// alternatives, before serialization. The YAML-level checker can also
// independently certify terminal coverage for simple published guards; it
// intentionally does not guess the type or value of an arbitrary expression.
function hasGuaranteedThrows(document, states, grouped) {
  const lengthOperator = grouped ? 'N\\.length' : 'LENGTH';
  const subject = '(?:(' + lengthOperator + ')\\((' + qualified + ')\\)|(' + qualified + '))';
  const conditions = (document.throws ?? []).map(item => item.when?.trim() ?? 'true');
  if (conditions.includes('true')) return true;

  const parameterTypes = document.P?.parameters ?? {};
  function totalType(name) {
    if (name.startsWith('P.')) return parameterTypes[name.slice(2)]?.type;
    if (name.startsWith('E.')) return states?.[name.slice(2)]?.type;
    const p = parameterTypes[name];
    const e = states?.[name];
    return p && e ? undefined : p?.type ?? e?.type;
  }
  const truth = new Set();
  const comparisons = new Map();
  const domains = { '<': 1, '==': 2, '>': 4, '<=': 3, '>=': 6, '!=': 5 };
  function recordComparison(subject, length, literal, operator) {
    const key = subject + ':' + literal;
    // Relative to this boundary, a natural length can only be greater
    // than a negative, never less than zero, nor equal to a fraction.
    const feasible = !length ? 7 : literal.startsWith('-') ? 4
      : literal === '0' ? 6 : literal.includes('.') ? 5 : 7;
    const covered = (comparisons.get(key) ?? 0) | domains[operator];
    comparisons.set(key, covered);
    return (covered & feasible) === feasible;
  }
  for (const condition of conditions) {
    const boolean = booleanGuard.exec(condition);
    if (boolean && totalType(boolean[2]) === 'bool'
        && Boolean(boolean[1]) === condition.endsWith(')')) {
      const key = boolean[2];
      const polarity = Boolean(boolean[1]);
      if (truth.has(key + ':' + !polarity)) return true;
      truth.add(key + ':' + polarity);
      continue;
    }

    // Relative to a single constant boundary, a non-null business number
    // lies in exactly one of less/equal/greater. Do not use this for native
    // machine floats, nullables, or receipt fields with a protected domain.
    const literalToken = String.raw`(-?(?:0|[1-9]\d*)(?:\.\d+)?)`;
    const opToken = '(<=|>=|==|!=|<|>)';
    const toRight = new RegExp(`^${subject}\\s*${opToken}\\s*${literalToken}$`, 'u').exec(condition);
    const toLeft = toRight ? null
      : new RegExp(`^${literalToken}\\s*${opToken}\\s*${subject}$`, 'u').exec(condition);
    if (!toRight && !toLeft) continue;
    const reverse = {'<': '>', '>': '<', '<=': '>=', '>=': '<=', '==': '==', '!=': '!='};
    const [length, lengthRoot, numberRoot, operator, boundary] = toRight
      ? toRight.slice(1) : [toLeft[3], toLeft[4], toLeft[5], reverse[toLeft[2]], toLeft[1]];
    const type = totalType(lengthRoot ?? numberRoot);
    // LENGTH is total only for a known non-null array root. A nullable
    // element type (number?[]) does not make the array itself nullable.
    if (length ? !type?.endsWith('[]') : type !== 'number') continue;
    const literal = boundary.replace(/(\.\d*?)0+$/, '$1').replace(/\.$/, '').replace(/^-0$/, '0');
    const operand = length ? 'LENGTH(' + lengthRoot + ')' : numberRoot;
    if (recordComparison(operand, length, literal, operator)) return true;
    // A known array length is discrete: > n is >= n + 1, and
    // <= n is < n + 1. Keep the original evidence as well for tests
    // that partition around equality at the original boundary.
    if (length && !literal.includes('.') && (operator === '>' || operator === '<=')) {
      const next = (BigInt(literal) + 1n).toString();
      if (recordComparison(operand, length, next, operator === '>' ? '>=' : '<')) return true;
    }
  }
  return false;
}

export function assertPers(document, label) {
  const validate = validators.get(document?.schema);
  assert.ok(validate, label + ': unsupported PERS schema ' + document?.schema);
  if (!validate(document)) assert.fail(label + ': ' + ajv.errorsText(validate.errors));
  const grouped = document.schema === 'normalizer.pers/2';
  const states = grouped ? document.E?.states : document.E;
  const tables = grouped ? document.E?.tables : document.E;
  const hasResult = Object.hasOwn(document, 'R');
  const definitelyThrows = hasGuaranteedThrows(document, states, grouped);
  assert.ok(hasResult || definitelyThrows, label + ': absent R needs a proven full-domain throw');
  assert.ok(!hasResult || !definitelyThrows, label + ': a guaranteed throw cannot also publish R');
  const types = document.types ?? {};
  const typeRef = (type, location) => {
    for (const member of type.split(' | ')) {
      const base = member.replace(/\[\]|\?/g, '');
      const intrinsic = grouped ? nativeTypes.has(base) || member === 'void' : member === 'unknown' || legacyScalars.has(base);
      assert.ok(intrinsic || Object.hasOwn(types, base), label + ': undeclared type ' + member + ' at ' + location);
    }
  };
  const fields = (object, location) => {
    for (const [name, type] of Object.entries(object)) {
      const field = location + '.' + name;
      if (typeof type === 'string') typeRef(type, field);
      else if (grouped && type.optional === true) typeRef(type.type, field);
      else fields(type, field);
    }
  };
  typeRef(document.entry.returns, 'entry.returns');
  for (const [name, declaration] of Object.entries(types)) {
    if (grouped) assert.ok(!nativeTypes.has(name) && name !== 'void', label + ': reserved type ' + name);
    fields(declaration.fields, 'types.' + name);
  }
  const parameters = Object.entries(document.P.parameters);
  if (grouped) {
    const positions = parameters.map(([, p]) => p.position).sort((a, b) => a - b);
    assert.ok(positions.every((position, i) => position === i), label + ': parameter positions must cover the entry signature');
  }
  for (const [name, parameter] of parameters) {
    if (parameter.type) typeRef(parameter.type, 'P.' + name);
    else fields(parameter.fields, 'P.' + name);
  }
  for (const [name, source] of Object.entries(states ?? {})) {
    if (source.type) typeRef(source.type, 'E.' + name);
    else if (source.kind !== 'acquisition') fields(source.fields ?? source.columns, 'E.' + name);
  }
  if (grouped) {
    for (const [name, table] of Object.entries(tables ?? {})) fields(table.columns ?? {}, 'E.tables.' + name);
  }
  const receipts = new Map();
  const receiptBindings = new Set((document.S ?? []).map(op => (op.call ?? op).result).filter(Boolean));
  const acquisitions = Object.entries(document.E ?? {}).filter(([, source]) => source.kind === 'acquisition')
    .sort(([left], [right]) => Number(left.slice(3)) - Number(right.slice(3)));
  let ordinal = 0;
  for (const [name] of acquisitions) {
    while (!grouped && document.E['$a_' + ordinal] && document.E['$a_' + ordinal].kind !== 'acquisition') ordinal++;
    assert.equal(name, '$a_' + ordinal++, label + ': noncontiguous acquisition identities');
  }
  const acquisitionByName = new Map(acquisitions);
  const checkReferences = (expression, location, availableAcquisitions = acquisitionByName,
      earlierThanS = null, latestClockPrefix = null) => {
    if (typeof expression !== 'string') return;
    if (grouped) {
      for (const [, role, literal, path] of expression.matchAll(scopedReference)) {
        if (!role) continue;
        const declarations = role === 'P' ? document.P.parameters : states ?? {};
        const found = literal
          ? Object.hasOwn(declarations, JSON.parse(literal))
          : Object.keys(declarations).some(key => key === path || path.startsWith(key + '.'));
        assert.ok(found, label + ': unknown ' + role + ' binding ' + (literal ?? path) + ' at ' + location);
      }
    }
    // PERS double-quoted text uses escapes; SQL text uses doubled single quotes.
    const tokens = /"(?:[^"\\]|\\[\s\S])*"|'(?:[^']|'')*'|(?<![.$\p{ID_Continue}\p{Sc}\p{Pc}\u200C\u200D])(?:([PE])\.)?(\$[ea]_\d+)(?![$\p{ID_Continue}\p{Sc}\p{Pc}\u200C\u200D])/gu;
    for (const [, qualifier, token] of expression.matchAll(tokens)) {
      if (!token) continue;
      const parameter = Object.hasOwn(document.P.parameters, token);
      const environment = states?.[token];
      if (qualifier === 'P') {
        assert.ok(parameter, label + ': unknown parameter P.' + token + ' at ' + location);
        continue;
      }
      if (qualifier === 'E') {
        assert.ok(environment, label + ': unknown source E.' + token + ' at ' + location);
        if (grouped || environment.kind !== 'acquisition') continue;
      } else if (!grouped && (parameter || environment?.kind === 'state' || environment?.kind === 'table')
          && !acquisitionByName.has(token) && !receiptBindings.has(token)) continue;
      if (token.startsWith('$e_')) {
        assert.ok(receipts.has(token), label + ': unbound receipt ' + token + ' at ' + location);
        if (latestClockPrefix !== null) {
          assert.ok(receipts.get(token) < latestClockPrefix, label + ': clock guard refers to a later receipt ' + token);
        }
      }
      if (token.startsWith('$a_')) {
        assert.ok(availableAcquisitions.has(token), label + ': unbound acquisition ' + token + ' at ' + location);
        if (earlierThanS !== null && acquisitionByName.get(token).afterS !== undefined) {
          assert.ok(acquisitionByName.get(token).afterS <= earlierThanS, label + ': S references a later clock ' + token);
        }
      }
    }
  };
  for (const [i, operation] of (document.S ?? []).entries()) {
    const location = 'S[' + i + ']';
    const { call, write, sql } = operation;
    const binding = call ?? (sql ? operation : null);
    if (call) typeRef(call.returns, location + '.call.returns');
    const checkSReferences = (expression, suffix) =>
      checkReferences(expression, location + suffix, acquisitionByName, i);
    checkSReferences((call ?? write ?? operation).when, '.when');
    call?.args.forEach((arg, j) => checkSReferences(arg, '.args[' + j + ']'));
    if (write) {
      if (grouped) checkSReferences(write.target, '.write.target');
      checkSReferences(write.value, '.write.value');
    }
    checkSReferences(sql, '.sql');
    if (binding) {
      assert.ok(!receipts.has(binding.result), label + ': duplicate receipt ' + binding.result + ' at ' + location);
      receipts.set(binding.result, i);
    }
  }
  const previousAcquisitions = new Set();
  let previousClockPrefix = 0;
  for (const [name, source] of acquisitions) {
    if (source.operation) {
      assert.equal(Object.hasOwn(source, 'afterS'), Object.hasOwn(document, 'S'),
        label + ': clock position must identify an existing S prefix');
      if (source.afterS !== undefined) {
        assert.ok(source.afterS >= previousClockPrefix && source.afterS <= document.S.length,
          label + ': invalid clock position in S');
        previousClockPrefix = source.afterS;
      }
    }
    checkReferences(source.when, 'E.' + name + '.when', previousAcquisitions, null, source.afterS ?? null);
    if (source.source) {
      const names = Array.isArray(source.source) ? source.source : [source.source];
      if (grouped && names.length > 1) {
        assert.deepEqual(names, [...names].sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b))),
          label + ': acquired tables must be listed in code point order');
      }
      for (const table of names) {
        assert.ok(tables && Object.hasOwn(tables, table) && (grouped || tables[table].kind === 'table'),
          label + ': wrong acquired table ' + table);
      }
    }
    for (const dependency of source.after ?? []) {
      assert.ok(receipts.has(dependency.result), label + ': unbound receipt ' + dependency.result + ' after table acquisition ' + name);
      if (grouped) {
        const write = document.S[receipts.get(dependency.result)].sql;
        const target = write && sqlTarget.exec(write)?.[1];
        assert.ok(target && [source.source].flat().includes(target),
          label + ': read dependency must write an observed table at ' + name);
      }
      checkReferences(dependency.when, 'E.' + name + '.after.when', previousAcquisitions);
    }
    previousAcquisitions.add(name);
  }
  checkReferences(document.R, 'R');
  for (const [i, declaration] of (document.throws ?? []).entries()) {
    if (grouped) {
      if (Object.hasOwn(declaration, 'payload')) {
        assert.notEqual(declaration.type, declaration.payload_type, label + ': redundant payload type');
        typeRef(declaration.payload_type ?? declaration.type, 'throws[' + i + '].payload');
      } else {
        assert.ok(!nativeTypes.has(declaration.type) && !/[|?\[]/.test(declaration.type),
          label + ': a directly thrown value must keep its payload');
      }
    }
    checkReferences(declaration.when, 'throws[' + i + '].when');
    checkReferences(declaration.payload, 'throws[' + i + '].payload');
  }
}
