import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import Ajv2020 from '../../../implementation/tools/frontend/node_modules/ajv/dist/2020.js';
import YAML from '../../../implementation/tools/frontend/node_modules/yaml/dist/index.js';

const contract = YAML.parse(readFileSync(new URL('../../../design/pers-schema.yaml', import.meta.url), 'utf8'));
const ajv = new Ajv2020({ allErrors: true });
const validate = ajv.compile(contract);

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
function hasGuaranteedThrows(document, states) {
  const subject = '(?:(N\\.length)\\((' + qualified + ')\\)|(' + qualified + '))';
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
    // N.length is total only for a known non-null array root. A nullable
    // element type (number?[]) does not make the array itself nullable.
    if (length ? !type?.endsWith('[]') : type !== 'number') continue;
    const literal = boundary.replace(/(\.\d*?)0+$/, '$1').replace(/\.$/, '').replace(/^-0$/, '0');
    const operand = length ? 'N.length(' + lengthRoot + ')' : numberRoot;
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

// JSON Schema checks lexical form; nested argument lists and exact declared
// specialization keys need a recursive grammar and reference resolution.
function parseTypes(text, fail, nominalOnly = false) {
  const nameToken = new RegExp(qualified, 'uy');
  let position = 0;
  function take(token) {
    if (!text.startsWith(token, position)) return false;
    position += token.length;
    return true;
  }
  function atom(depth) {
    if (depth > 96) fail('type arguments are nested too deeply');
    const start = position;
    nameToken.lastIndex = position;
    const match = nameToken.exec(text);
    if (!match) fail('expected a type name');
    const name = match[0];
    position = nameToken.lastIndex;
    const arguments_ = [];
    if (take('<')) {
      if (nativeTypes.has(name) || name === 'void') fail('reserved generic type name ' + name);
      do { arguments_.push(...union(depth + 1)); } while (take(', '));
      if (!take('>')) fail('expected a closing >');
    }
    const key = text.slice(start, position);
    if (!nominalOnly || depth > 0) {
      take('?');
      while (take('[]')) take('?');
    }
    if (name === 'void' && (depth > 0 || text !== 'void')) fail('void is not a value type');
    return {key, arguments: arguments_};
  }
  function union(depth) {
    const members = [atom(depth)];
    while (take(' | ')) members.push(atom(depth));
    return members;
  }
  const result = nominalOnly ? [atom(0)] : union(0);
  if (position !== text.length) fail('unexpected type token at character ' + (position + 1));
  return result;
}

export function assertPers(document, label) {
  assert.equal(document?.schema, contract.$id, label + ': expected ' + contract.$id + ', received ' + document?.schema);
  if (!validate(document)) assert.fail(label + ': ' + ajv.errorsText(validate.errors));
  const states = document.E?.states;
  const tables = document.E?.tables;
  const hasResult = Object.hasOwn(document, 'R');
  const definitelyThrows = hasGuaranteedThrows(document, states);
  assert.ok(hasResult || definitelyThrows, label + ': absent R needs a proven full-domain throw');
  assert.ok(!hasResult || !definitelyThrows, label + ': a guaranteed throw cannot also publish R');
  const types = document.types ?? {};
  const parse = (type, location, nominalOnly = false) => parseTypes(type, detail =>
    assert.fail(label + ': invalid type ' + type + ' at ' + location + ': ' + detail), nominalOnly);
  const checkType = ({key, arguments: args}, location) => {
    const intrinsic = nativeTypes.has(key) || key === 'void';
    assert.ok(intrinsic || Object.hasOwn(types, key), label + ': undeclared type ' + key + ' at ' + location);
    for (const arg of args) checkType(arg, location);
  };
  const typeRef = (type, location) => {
    for (const member of parse(type, location)) checkType(member, location);
  };
  const fields = (object, location) => {
    for (const [name, type] of Object.entries(object)) {
      const field = location + '.' + name;
      if (typeof type === 'string') typeRef(type, field);
      else if (type.optional === true) typeRef(type.type, field);
      else fields(type, field);
    }
  };
  typeRef(document.entry.returns, 'entry.returns');
  for (const [name, declaration] of Object.entries(types)) {
    assert.ok(!nativeTypes.has(name) && name !== 'void', label + ': reserved type ' + name);
    for (const arg of parse(name, 'types.' + name, true)[0].arguments) checkType(arg, 'types.' + name);
    fields(declaration.fields, 'types.' + name);
  }
  const parameters = Object.entries(document.P.parameters);
  const positions = parameters.map(([, p]) => p.position).sort((a, b) => a - b);
  assert.ok(positions.every((position, i) => position === i), label + ': parameter positions must cover the entry signature');
  for (const [name, parameter] of parameters) {
    if (parameter.type) typeRef(parameter.type, 'P.' + name);
    else fields(parameter.fields, 'P.' + name);
  }
  for (const [name, source] of Object.entries(states ?? {})) {
    if (source.type) typeRef(source.type, 'E.' + name);
    else fields(source.fields, 'E.' + name);
  }
  for (const [name, table] of Object.entries(tables ?? {})) fields(table.columns ?? {}, 'E.tables.' + name);
  const receipts = new Map();
  const acquisitions = Object.entries(document.E ?? {}).filter(([, source]) => source.kind === 'acquisition')
    .sort(([left], [right]) => Number(left.slice(3)) - Number(right.slice(3)));
  let ordinal = 0;
  for (const [name] of acquisitions) {
    assert.equal(name, '$a_' + ordinal++, label + ': noncontiguous acquisition identities');
  }
  const acquisitionByName = new Map(acquisitions);
  const checkReferences = (expression, location, availableAcquisitions = acquisitionByName,
      earlierThanS = null, latestSPrefix = null) => {
    if (typeof expression !== 'string') return;
    for (const [, role, literal, path] of expression.matchAll(scopedReference)) {
      if (!role) continue;
      const declarations = role === 'P' ? document.P.parameters : states ?? {};
      const found = literal
        ? Object.hasOwn(declarations, JSON.parse(literal))
        : Object.keys(declarations).some(key => key === path || path.startsWith(key + '.'));
      assert.ok(found, label + ': unknown ' + role + ' binding ' + (literal ?? path) + ' at ' + location);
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
        continue;
      }
      if (token.startsWith('$e_')) {
        assert.ok(receipts.has(token), label + ': unbound receipt ' + token + ' at ' + location);
        if (latestSPrefix !== null) {
          assert.ok(receipts.get(token) < latestSPrefix, label + ': acquisition guard refers to a later receipt ' + token);
        }
      }
      if (token.startsWith('$a_')) {
        assert.ok(availableAcquisitions.has(token), label + ': unbound acquisition ' + token + ' at ' + location);
        if (earlierThanS !== null && acquisitionByName.get(token).afterS !== undefined) {
          assert.ok(acquisitionByName.get(token).afterS <= earlierThanS, label + ': S references a later acquisition ' + token);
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
      checkSReferences(write.target, '.write.target');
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
    if (source.source && source.afterS !== undefined) {
      assert.ok(document.S && source.afterS <= document.S.length,
        label + ': invalid table acquisition position in S');
    }
    checkReferences(source.when, 'E.' + name + '.when', previousAcquisitions, null, source.afterS ?? null);
    if (source.source) {
      const names = Array.isArray(source.source) ? source.source : [source.source];
      if (names.length > 1) {
        assert.deepEqual(names, [...names].sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b))),
          label + ': acquired tables must be listed in code point order');
      }
      for (const table of names) {
        assert.ok(tables && Object.hasOwn(tables, table),
          label + ': wrong acquired table ' + table);
      }
    }
    for (const dependency of source.after ?? []) {
      assert.ok(receipts.has(dependency.result), label + ': unbound receipt ' + dependency.result + ' after table acquisition ' + name);
      const write = document.S[receipts.get(dependency.result)].sql;
      const target = write && sqlTarget.exec(write)?.[1];
      assert.ok(target && [source.source].flat().includes(target),
        label + ': read dependency must write an observed table at ' + name);
      assert.ok(source.afterS !== undefined && receipts.get(dependency.result) < source.afterS,
        label + ': read dependency must precede the table acquisition at ' + name);
      checkReferences(dependency.when, 'E.' + name + '.after.when', previousAcquisitions, null, source.afterS);
    }
    previousAcquisitions.add(name);
  }
  checkReferences(document.R, 'R');
  for (const [i, declaration] of (document.throws ?? []).entries()) {
    if (Object.hasOwn(declaration, 'payload')) {
      assert.notEqual(declaration.type, declaration.payload_type, label + ': redundant payload type');
      typeRef(declaration.payload_type ?? declaration.type, 'throws[' + i + '].payload');
    } else {
      assert.ok(!nativeTypes.has(declaration.type) && !/[|?\[]/.test(declaration.type),
        label + ': a directly thrown value must keep its payload');
    }
    checkReferences(declaration.when, 'throws[' + i + '].when');
    checkReferences(declaration.payload, 'throws[' + i + '].payload');
  }
}
