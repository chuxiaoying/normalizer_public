import { readSourceText } from './source-text.mjs';
// Standalone TypeScript source, checked and lowered without executing user code.
// It parses, never executes, the module and uses the shared PERS kernel.
import { expectCondition, DiagnosticFailure, panic } from '../diagnostics/internal.mjs';
import { dirname } from 'node:path';
import ts from 'typescript';
import { closedReceiver } from './module-receiver.mjs';
import { localDirectives } from './local-directives.mjs';
import { checkedProjectModules, hasProjectImports } from './module-links.mjs';
import { definedModuleExport, directThrowLiteral, exactIntegerLiteral, isLocalExportList, lowerExpression, nativeTextErrorConstructor, plainRecordFieldName, staticMemberName, textWireValue, transparentNativeTextErrorClass, unreferencedName, unwrapParens as unwrap } from './source-syntax.mjs';
import { eventContract } from './module-event-project.mjs';
import { normalizerMarkers } from './module-projection.mjs';
import { compileTypedTuple } from './module-tuple.mjs';
import { compileTypedListener, isListenerSlot } from './module-listener.mjs';
import { callableInput, checkedTypeScript, failTypedModule, isCompilerLibrary, libraryDeclaration, projectTypeScriptOptions, typedModuleAst } from './typed-module.mjs';
import { entryLocator } from './entry-locator.mjs';
import { nativeTextFlow, unknownValueModule } from './module-unknown-text.mjs';
import { projectSources } from './project-source.mjs';
import {hasLocalDirectiveNamespace, isOfficialNamespaceImport, lowerRoundScale, standardCalls} from './standard-library.mjs';

const domains = new Map([['number', ['int', 'number']], ['boolean', ['boolean', 'bool']], ['string', ['String', 'text']]]);
const scalar = domain => domains.get(domain)?.[1];
const readonlyVector = 'ReadonlyArray<number>';
const nullableVector = 'ReadonlyArray<number>|null';
const readonlyMap = 'ReadonlyMap<string,string>';
const nullableText = 'string|null';
const nullableNumber = 'number|null';
const isNullableNumber = type => type.isUnion() && type.types.some(part => part.flags & ts.TypeFlags.Null)
  && type.types.every(part => part.flags & (ts.TypeFlags.NumberLike | ts.TypeFlags.Null));
const isTextDomain = kind => kind === 'text' || kind === 'text?';
const parameter = domain => scalar(domain) ?? (domain === readonlyVector ? 'number[]'
  : domain === nullableVector ? 'number[]?'
  : domain === nullableText ? 'text?' : domain === nullableNumber ? 'number?'
  : domain === 'unknown' || domain === 'undefined' ? domain : null);
const valueType = domain => domain === readonlyVector ? 'vector<decimal>'
  : domain === nullableVector ? 'seq<decimal>'
  : domain === 'number' ? 'decimal' : domain === nullableNumber ? 'decimal?'
  : domain === 'string' ? 'text?' : domain === 'unknown' ? 'ts_unknown_input' : parameter(domain);
function resolvedParameter(type, checker) {
  // The checker recognizes the built-in Array and ReadonlyArray declarations.
  if (type && checker.isArrayType(type)) {
    const [item, ...extra] = checker.getTypeArguments(type);
    if (item?.flags === ts.TypeFlags.Number && !extra.length) return readonlyVector;
  }
  if (type?.isUnion() && type.types.length === 2
      && type.types.some(member => member.flags === ts.TypeFlags.String)
      && type.types.some(member => member.flags === ts.TypeFlags.Null)) return nullableText;
  // Use only resolved primitive domains. Do not fall back to the
  // source spelling: it could match an internal carrier string even when
  // the compiler resolved a different declaration.
  if (type?.flags === ts.TypeFlags.Number) return 'number';
  if (type?.flags === ts.TypeFlags.String) return 'string';
  if (type?.flags === ts.TypeFlags.Undefined) return 'undefined';
  if (type?.flags === ts.TypeFlags.Unknown) return 'unknown';
  if (type && (type.flags & ts.TypeFlags.Boolean)) return 'boolean';
}

function declaredRecord(node, checker, anonymousName) {
  if (!node || !checker) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:57:26"); }
  const declared = checker.getTypeAtLocation(node);
  const present = checker.getNonNullableType(declared);
  const nullable = declared.isUnion() && declared.types.some(part => part.flags & ts.TypeFlags.Null)
    && declared.types.every(part => part === present || part.flags & ts.TypeFlags.Null);
  if (anonymousName && (ts.isTypeLiteralNode(node) || ts.isIntersectionTypeNode(node)))
    return resolvedAnonymousRecord(declared, checker, node, anonymousName);
  if (!ts.isTypeReferenceNode(node) && !nullable) return;
  let remaining = 4096;
  const visit = (type, active) => {
    if (active.has(type)) panic.unexpected("coverage blind spot: frontend/standalone.mjs:56:27");
    if (--remaining < 0 || active.size > 96)
      panic.capacity('named record shape expansion exceeds its analysis budget');
    active.add(type);
    try { return resolvedRecord(type, checker, node, nested => visit(nested, active)); }
    finally { active.delete(type); }
  };
  const record = visit(nullable ? present : declared, new Set());
  if (!record) return;
  return {...record, nullable};
}

const simpleRecordName = name => ts.isIdentifierText(name, ts.ScriptTarget.ES2022);
const reservedRecordNames = new Set(['void','unknown','number','money','date','instant','bool','text','bytes']);
const admissibleRecordName = name => simpleRecordName(name) && !reservedRecordNames.has(name);

const recordFieldWire = field => typeof field === 'string' ? valueType(field) : field.wire;
const recordFieldDomain = field => typeof field === 'string' ? parameter(field) : field.name;
const optionalRecordField = field => typeof field === 'string'
  ? {name: parameter(field), wire: valueType(field), scalarValue: true, optional: true}
  : {...field, optional: true};

// Preserve the full compiler-declared alternatives of a data field.
// A literal subtype cannot be widened to a whole primitive domain.
function scalarFieldUnion(type, checker) {
  if (!type.isUnion()) return;
  const members = [...type.types];
  const truths = members.filter(member => member.flags === ts.TypeFlags.BooleanLiteral);
  if (truths.length === 2) {
    members.push(checker.getBooleanType());
  }
  const domains = members
    .filter(member => truths.length !== 2 || member.flags !== ts.TypeFlags.BooleanLiteral)
    .map(member => member.flags === ts.TypeFlags.Undefined ? 'undefined'
      : resolvedParameter(member, checker));
  if (domains.length < 2 || domains.some(domain => !['number', 'string', 'boolean', 'undefined'].includes(domain)))
    panic.unexpected("[盲点暴力改写] JSB standalone:114:5:114:12");
  // On this closed domain, source and PERS labels have the same lexical
  // order: boolean/bool, number, string/text, undefined.
  domains.sort();
  const name = domains.map(domain => domain === 'undefined' ? domain : parameter(domain)).join(' | ');
  const wire = 'union<' + domains.map(domain => domain === 'undefined' ? domain : valueType(domain)).join('|') + '>';
  return {name, wire, scalarValue: true};
}

// Under the fixed strict checker an optional property's read type includes
// undefined. Types that absorb it (e.g. unknown) are not scalar records.
function recordScalarField(type, checker) {
  const domain = isNullableNumber(type) && checker.getNonNullableType(type).flags === ts.TypeFlags.Number
    ? nullableNumber : resolvedParameter(type, checker);
  return ['number', 'boolean', 'string', nullableText, nullableNumber].includes(domain)
    ? domain : scalarFieldUnion(type, checker);
}

function resolvedAnonymousRecord(type, checker, node, binding) {
  const parts = type.isIntersection() ? type.types : [type];
  if (!parts.every(part => part.flags & ts.TypeFlags.Object
      && part.objectFlags & ts.ObjectFlags.Anonymous
      && part.getSymbol()?.declarations?.every(ts.isTypeLiteralNode)))
    panic.unexpected("[盲点暴力改写] JSB standalone:137:5:137:12");
  const members = checker.getPropertiesOfType(type);
  if (!members.length || checker.getIndexInfosOfType(type).length
      || type.getCallSignatures().length || type.getConstructSignatures().length)
    return;
  const fields = new Map();
  for (const member of members) {
    if (!member.declarations?.every(declaration =>
      ts.isPropertySignature(declaration) && plainRecordFieldName(declaration.name) !== undefined))
      return;
    const actual = checker.getTypeOfSymbolAtLocation(member, node);
    const field = recordScalarField(actual, checker);
    if (!field) return;
    const optional = Boolean(member.flags & ts.SymbolFlags.Optional);
    fields.set(member.name, optional ? optionalRecordField(field) : field);
  }
  const wire = 'record<' + Array.from(fields, ([key, field]) =>
    key + (field.optional ? '?' : '') + ':' + recordFieldWire(field)).sort().join(',') + '>';
  return {name: '@anonymous:' + binding, declaration: node, fields, wire, inline: true};
}

function closedInterfaceMembers(type, checker) {
  const visited = new Set(), pending = [type];
  while (pending.length) {
    const current = pending.pop();
    if (visited.has(current)) continue;
    visited.add(current);
    if (visited.size > 4096) panic.capacity('interface hierarchy exceeds its analysis budget');
    const declarations = current.getSymbol()?.declarations;
    if (!declarations?.length || declarations.some(part =>
      !ts.isInterfaceDeclaration(part) || part.getSourceFile().isDeclarationFile
      || part.members.some(member =>
        !ts.isPropertySignature(member) || plainRecordFieldName(member.name) === undefined)))
      return;
    pending.push(...checker.getBaseTypes(current));
  }
  // Use the compiler's effective members: a narrowed override replaces the
  // inherited declaration, and merged declarations publish a field only once.
  return checker.getPropertiesOfType(type).map(property => property.declarations?.[0]);
}

function resolvedRecord(type, checker, node, nestedRecord) {
  if (!(type.flags & ts.TypeFlags.Object)) panic.unexpected("[盲点暴力改写] JSB standalone:179:44:179:51");
  const symbol = type.aliasSymbol ?? type.getSymbol();
  const declarations = symbol?.declarations ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:88:48");
  const isInterface = declarations.every(ts.isInterfaceDeclaration);
  if (declarations.length === 0 || (declarations.length !== 1 && !isInterface)) return;
  const [declaration] = declarations;
  if (declarations.some(part => part.getSourceFile().isDeclarationFile))
    panic.unexpected("coverage blind spot: frontend/standalone.mjs:74:54");
  const dataClass = inertSourceClass(declaration, checker);
  const members = isInterface
    ? closedInterfaceMembers(type, checker)
    : dataClass ? checker.getPropertiesOfType(type).map(property => property.valueDeclaration)
      : ts.isTypeAliasDeclaration(declaration) && ts.isTypeLiteralNode(declaration.type)
        ? declaration.type.members : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:100:38");
  if (!members?.length) return;
  const baseName = symbol.name;
  if (!baseName) panic.unexpected("[盲点暴力改写] JSB standalone:195:14:195:21");
  const arity = declaration.typeParameters?.length ?? 0;
  let specialization;
  if (arity) {
    const types = type.aliasTypeArguments ?? (type.objectFlags & ts.ObjectFlags.Reference
      ? checker.getTypeArguments(type).slice(0, arity) : []);
    if (types.length !== arity) fail('named data type requires closed type arguments: ' + baseName);
    const arguments_ = types.map(argument => {
      const field = recordScalarField(argument, checker);
      if (field) return recordFieldDomain(field);
      const domain = resolvedParameter(argument, checker);
      if (domain) return parameter(domain);
      if (argument.flags & ts.TypeFlags.Null) return 'null';
      if (argument.flags & ts.TypeFlags.Object) {
        const record = nestedRecord(argument);
        if (record) return record;
      }
      fail('unsupported closed type argument in ' + baseName + ': ' + checker.typeToString(argument));
    });
    specialization = {arguments: arguments_};
  }
  const name = specialization ? specializedRecordName(baseName, specialization.arguments) : baseName;
  const fields = new Map();
  for (const member of members) {
    const plainField = member && (dataClass ? ts.isPropertyDeclaration(member) : ts.isPropertySignature(member));
    if (!plainField) panic.unexpected("[盲点暴力改写] JSB standalone:199:22:199:29");
    const key = plainRecordFieldName(member.name);
    if (key === undefined) panic.unexpected("[盲点暴力改写] JSB standalone:201:28:201:35");
    const property = checker.getPropertyOfType(type, key);
    if (!property) panic.unexpected("coverage blind spot: frontend/standalone.mjs:88:20");
    const actual = checker.getTypeOfSymbolAtLocation(property, node);
    const field = recordScalarField(actual, checker) ?? nestedRecord(actual);
    if (!field) panic.unexpected("[盲点暴力改写] JSB standalone:206:17:206:24");
    fields.set(key, member.questionToken ? optionalRecordField(field) : field);
  }
  const wire = 'record<' + Array.from(fields, ([key, field]) =>
    key + (field.optional ? '?' : '') + ':' + recordFieldWire(field)).sort().join(',') + '>';
  return {name, baseName, declaration, fields, wire, specialization};
}

function specializedRecordName(base, arguments_) {
  return base + '<' + arguments_.map(argument => typeof argument === 'string' ? argument : argument.name).join(', ') + '>';
}

// Pick names by resolved declaration, not by the source's import aliases.
function qualifyRecords(roots, moduleLabel) {
  const all = new Set();
  const declarations = new Map();
  function collect(record) {
    if (all.has(record)) return;
    all.add(record);
    if (!record.inline) {
      if (!declarations.has(record.baseName)) declarations.set(record.baseName, new Set());
      declarations.get(record.baseName).add(record.declaration);
    }
    for (const argument of record.specialization?.arguments ?? []) {
      if (typeof argument !== 'string') collect(argument);
    }
    for (const field of record.fields.values()) {
      if (typeof field !== 'string' && !field.scalarValue) collect(field);
    }
  }
  roots.forEach(collect);
  const modulePath = declaration => moduleLabel(declaration.getSourceFile())
    .replace(/\.tsx?$/, '').split(/[\\/]/);
  function qualifiedBase(record) {
    const base = record.baseName;
    const competing = declarations.get(base);
    if (competing.size === 1 && !reservedRecordNames.has(base)) return base;
    const path = modulePath(record.declaration);
    for (let count = 1; count <= path.length; count++) {
      const suffix = path.slice(-count);
      if (!suffix.every(simpleRecordName)) break;
      if ([...competing].every(other => other === record.declaration
          || modulePath(other).slice(-count).join('.') !== suffix.join('.'))) {
        return suffix.join('.') + '.' + base;
      }
    }
    fail('data type lacks a unique declaration name: ' + base);
  }
  const done = new Set();
  function qualify(record) {
    if (done.has(record)) return;
    done.add(record);
    if (record.inline) return;
    const arguments_ = record.specialization?.arguments ?? [];
    arguments_.filter(argument => typeof argument !== 'string').forEach(qualify);
    const base = qualifiedBase(record);
    record.name = record.specialization ? specializedRecordName(base, arguments_) : base;
  }
  all.forEach(qualify);
}

const compilerLibrary = dirname(ts.getDefaultLibFilePath({}));
function declaredOrderedMap(node, checker) {
  if (!node || !checker) return false;
  const type = checker.getTypeAtLocation(node);
  const symbol = type.target?.symbol;
  if (symbol?.name !== 'ReadonlyMap' || !symbol.declarations?.length
      || !symbol.declarations.every(declaration =>
        isCompilerLibrary(declaration.getSourceFile().fileName, compilerLibrary))) {
    return false;
  }
  const [key, value, ...extra] = checker.getTypeArguments(type);
  return !extra.length && key?.flags === ts.TypeFlags.String && value?.flags === ts.TypeFlags.String;
}
const internal = (op, fields) => ({op, ...fields});
const fail = failTypedModule;

function namedParameters(parameters) {
  const names = new Set();
  for (const param of parameters) {
    if (!ts.isIdentifier(param.name) || param.dotDotDotToken || param.questionToken)
      return {error: `expected named non-rest parameters, found ${param.getText()}`};
    names.add(param.name.text);
  }
  return {names};
}

function orderedMapText(node, names, provenNonNull) {
  if (ts.isStringLiteralLike(node)) return {kind: 'literal', text: textWireValue(node.text)};
  const binding = ts.isIdentifier(node) && names.get(node.text);
  if (binding && (binding.type === 'text' || binding === provenNonNull)) {
    return {kind: 'parameter', name: binding.name};
  }
  panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:155:3");
}

function orderedMapRows(array, names, arrays, checker) {
  const entry = (node, present) => {
    node = unwrap(node);
    if (ts.isAssertionExpression(node) && ts.isConstTypeReference(node.type)) node = unwrap(node.expression);
    if (!ts.isArrayLiteralExpression(node) || node.elements.length !== 2)
      { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:163:7"); }
    const [keyNode, value] = node.elements.map(unwrap);
    const key = orderedMapText(keyNode, names, present);
    const source = orderedMapText(value, names, present);
    const row = {key: key.kind === 'literal' ? key.text : key, source};
    // The original encoding uses the value itself to determine presence.
    if (present?.name === source.name) return row;
    const presence = present ? {kind: 'when_non_null', name: present.name} : {kind: 'always'};
    return {...row, presence};
  };
  return array.elements.flatMap(row => {
    if (!ts.isSpreadElement(row)) return [entry(row)];
    const candidate = unwrap(row.expression);
    const boundRows = ts.isIdentifier(candidate) && arrays.get(checker.getSymbolAtLocation(candidate));
    if (boundRows) return boundRows;
    const conditional = ts.isConditionalExpression(candidate);
    const cond = conditional && unwrap(candidate.condition);
    const operator = cond && ts.isBinaryExpression(cond) && cond.operatorToken.kind;
    const nullFirst = operator === ts.SyntaxKind.EqualsEqualsEqualsToken;
    const empty = conditional && unwrap(nullFirst ? candidate.whenTrue : candidate.whenFalse);
    const present = conditional && unwrap(nullFirst ? candidate.whenFalse : candidate.whenTrue);
    if ((!nullFirst && operator !== ts.SyntaxKind.ExclamationEqualsEqualsToken)
        || !empty || !ts.isArrayLiteralExpression(empty) || empty.elements.length
        || !present || !ts.isArrayLiteralExpression(present))
      { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:187:7"); }
    const operands = [unwrap(cond.left), unwrap(cond.right)];
    const nullIndex = operands.findIndex(operand => operand.kind === ts.SyntaxKind.NullKeyword);
    const subject = operands[1 - nullIndex];
    const binding = nullIndex >= 0 && subject && ts.isIdentifier(subject) && names.get(subject.text);
    if (binding?.type !== 'text?') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:192:36"); }
    return present.elements.map(row => entry(row, binding));
  });
}

function mapEntries(node, names, arrays, checker) {
  node = unwrap(node);
  if (!ts.isNewExpression(node) || node.arguments?.length !== 1)
    { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:200:5"); }
  const ctor = unwrap(node.expression);
  const receiver = ts.isPropertyAccessExpression(ctor) && checker.getSymbolAtLocation(ctor.expression);
  const name = receiver?.name === 'globalThis' && !receiver.declarations?.length ? ctor.name : ctor;
  const symbol = ts.isIdentifier(name) && checker.getSymbolAtLocation(name);
  if (symbol?.name !== 'Map' || !symbol.valueDeclaration
      || !isCompilerLibrary(symbol.valueDeclaration.getSourceFile().fileName, compilerLibrary))
    { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:207:5"); }
  const argument = unwrap(node.arguments[0]);
  const entries = ts.isArrayLiteralExpression(argument) ? orderedMapRows(argument, names, arrays, checker)
    : ts.isIdentifier(argument) && arrays.get(checker.getSymbolAtLocation(argument));
  if (!entries) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:211:17"); }
  return entries;
}

const numericOperators = {
  '+': ['number', 'add'], '-': ['number', 'sub'], '*': ['number', 'mul'],
  '>': ['bool', 'gt'], '<': ['bool', 'lt'],
  '>=': ['bool', 'lt', true], '<=': ['bool', 'gt', true],
  '===': ['bool', 'eq'], '!==': ['bool', 'eq', true],
};

function compileUnknownValue(sf, fn, file, entry, checker, allowTypeImports = false) {
  if (!fn.parameters.some(param => checker.getTypeAtLocation(param.name).flags & ts.TypeFlags.Unknown)) return;
  const [statement] = fn.body.statements;
  const [parameter] = fn.parameters;
  const simple = fn.parameters.length === 1 && fn.body.statements.length === 1
    && (ts.isThrowStatement(statement) || ts.isReturnStatement(statement))
    && statement.expression && ts.isIdentifier(unwrap(statement.expression))
    && !fn.asteriskToken && !fn.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.AsyncKeyword)
    && checker.getSymbolAtLocation(unwrap(statement.expression)) === checker.getSymbolAtLocation(parameter.name)
    && unknownValueModule(sf, fn, checker, allowTypeImports);
  const signature = checker.getSignatureFromDeclaration(fn);
  const returnedType = signature && checker.getReturnTypeOfSignature(signature);
  if (simple) {
    const name = parameter.name.text;
    const params = [{publicName: name, name, position: 0, domain: 'unknown'}];
    if (ts.isThrowStatement(statement) && (returnedType?.flags & ts.TypeFlags.Void)) {
      return projectInput(file, entry, params, 'void', false, 'void',
        {op: 'source.throw_unknown_input', name}, fn.getText(sf));
    }
    if (ts.isReturnStatement(statement) && (returnedType?.flags & ts.TypeFlags.Unknown)) {
      return projectInput(file, entry, params, 'unknown', false, 'unknown',
        {op: 'var', name}, fn.getText(sf));
    }
  }
  if (!(returnedType?.flags & ts.TypeFlags.String)) return;
  const general = nativeTextFlow(sf, fn, checker, file + '#' + entry, allowTypeImports);
  if (general) {
    return projectInput(file, entry, general.params, 'string', false, 'text',
      {op: 'action', returns: 'text?', steps: general.steps}, fn.getText(sf),
      {exceptions: general.exceptions, literalCallTargets: general.literalCallTargets});
  }
  const first = fn.body.statements[0];
  if (!first || !ts.isIfStatement(first))
    fail('returning text from an unknown input requires a native type decision');
  fail('native text flow requires strict native comparisons and a proved text result on every normal path');
}

function compile(source, file, entry, physicalPath, linked, compilerOptions) {
  if (entry.includes('.')) {
    if (!linked) panic.unreachable('object receiver requires the admitted TypeScript project graph');
    const {ast: sf} = linked;
    const {fn, fields, getters, assembly, assembledFields} = closedReceiver(sf, entry, fail, {linked: true});
    const formals = namedParameters(fn.parameters);
    if (formals.error) fail(file + ': ' + formals.error);
    return lowerScalarBody(sf, fn, file, entry, formals.names, {
      receiverFields: fields, receiverGetters: getters, receiverAssembly: assembly, assembledFields, linked,
    });
  }
  if (linked) {
    const sf = linked.ast;
    const fn = definedModuleExport(sf, entry, fail);
    const formals = namedParameters(fn.parameters);
    if (formals.error) fail(file + ': ' + formals.error);
    return compileUnknownValue(sf, fn, file, entry, linked.checker, true)
      ?? lowerScalarBody(sf, fn, file, entry, formals.names, {linked});
  }
  const {sf, fn} = typedModuleAst(source, physicalPath, entry);
  const formals = namedParameters(fn.parameters);
  if (formals.error) panic.unexpected("[盲点暴力改写] JSB standalone:371:22:371:56");
  if (fn.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.AsyncKeyword)
      && sf.statements.some(statement => normalizerMarkers(statement, fail).has('external'))) {
    const project = eventContract(file, source, entry, physicalPath, {valueResult: true, parsed: sf, ...compilerOptions});
    return {binding: project.entries[0], project, moduleFile: 'Prepared.ts'};
  }
  const voidEntry = fn.type?.kind === ts.SyntaxKind.VoidKeyword;
  const isStateEvent = voidEntry && fn.body.statements.some(st => ts.isExpressionStatement(st)
    && ts.isBinaryExpression(st.expression)
    && [ts.SyntaxKind.EqualsToken, ts.SyntaxKind.PlusEqualsToken, ts.SyntaxKind.BarBarEqualsToken,
      ts.SyntaxKind.QuestionQuestionEqualsToken].includes(st.expression.operatorToken.kind)
    && staticMemberName(st.expression.left) !== undefined);
  function synchronousEvent() {
    const project = eventContract(file, source, entry, physicalPath, {synchronous: true, parsed: sf, ...compilerOptions});
    return {binding: project.entries[0], project, moduleFile: 'Prepared.ts'};
  }
  if (isStateEvent) return synchronousEvent();
  const usesStandard = sf.statements.some(isOfficialNamespaceImport);
  const checker = checkedTypeScript(physicalPath, sf, fail, {allowOfficial: usesStandard, ...compilerOptions, sourceLabel: file});
  const unknown = compileUnknownValue(sf, fn, file, entry, checker);
  if (unknown) return unknown;
  const isListener = voidEntry && fn.body.statements.some(st => ts.isVariableStatement(st)
    && st.declarationList.flags & ts.NodeFlags.Let && st.declarationList.declarations.some(isListenerSlot));
  if (voidEntry && !isListener) return synchronousEvent();
  const first = fn.body.statements[0];
  // Literal destructuring stays in the ordinary expression and statement path.
  const isTuple = first && ts.isVariableStatement(first)
    && first.declarationList.declarations.some(decl => ts.isArrayBindingPattern(decl.name)
      && decl.initializer && !ts.isArrayLiteralExpression(unwrap(decl.initializer)))
    && sf.statements.some(node => ts.isTypeAliasDeclaration(node) && ts.isTupleTypeNode(node.type));
  if (isListener || isTuple) {
    if (usesStandard) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:315:23"); }
    if (fn.parameters.some(p => p.type?.kind !== ts.SyntaxKind.BooleanKeyword)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:316:81"); }
    const shape = isListener ? compileTypedListener(checker, sf, fn, file)
      : compileTypedTuple(checker, sf, fn);
    const params = shape.params.map((name, position) => ({publicName: name, name, position, domain: 'boolean'}));
    const returns = isListener ? 'void' : 'number';
    return projectInput(file, entry, params, returns, false, returns, shape.result, shape.excerpt, shape);
  }
  return lowerScalarBody(sf, fn, file, entry, formals.names, {typeChecker: checker, officialChecker: usesStandard ? checker : undefined});
}

function inertSourceClass(node, checker) {
  return ts.isClassDeclaration(node) && node.name
    && (!node.heritageClauses?.length || (checker && node.heritageClauses.every(clause =>
      clause.token === ts.SyntaxKind.ExtendsKeyword && clause.types.every(({expression}) => {
        // The parent binding has already been initialized with a plain class.
        const name = unwrap(expression);
        const base = ts.isIdentifier(name) && checker.getSymbolAtLocation(name)?.valueDeclaration;
        return base?.parent === node.parent && base.pos < node.pos && inertSourceClass(base);
      }))))
    && !node.modifiers?.some(modifier => modifier.kind !== ts.SyntaxKind.AbstractKeyword)
    && node.members.every(member =>
      ts.isPropertyDeclaration(member) && ts.isIdentifier(member.name)
      && !member.modifiers?.some(modifier => modifier.kind !== ts.SyntaxKind.ReadonlyKeyword));
}

function addModuleLiterals(statement, source, literals) {
  if (!ts.isVariableStatement(statement) || ((statement.modifiers) == null ? undefined : panic.unexpected("coverage blind spot: d299060b0:tools/frontend/standalone.mjs:342:64"))
      || ![ts.NodeFlags.Let, ts.NodeFlags.Const].includes(statement.declarationList.flags & ts.NodeFlags.BlockScoped)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:345:120"); }
  for (const declaration of statement.declarationList.declarations) {
    if (!ts.isIdentifier(declaration.name) || !declaration.initializer) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:347:73"); }
    const initializer = unwrap(declaration.initializer);
    const numeric = ts.isPrefixUnaryExpression(initializer)
      && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:350:10")
      ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:351:9") : initializer;
    if (!ts.isNumericLiteral(numeric) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:352:42")
        && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:353:12")) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:353:124"); }
    literals.set(declaration, lowerExpression(initializer, source));
  }
  return true;
}

function isWrittenBinding(target) {
  for (let parent = target.parent; ; target = parent, parent = parent.parent) {
    if (ts.isDeleteExpression(parent)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:361:40"); }
    if (ts.isBinaryExpression(parent)) {
      const operator = parent.operatorToken.kind;
      return parent.left === target && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:364:40") && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:364:85");
    }
    if (ts.isPrefixUnaryExpression(parent) || ts.isPostfixUnaryExpression(parent))
      { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:367:7"); }
    if (ts.isForInStatement(parent) || ts.isForOfStatement(parent)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:368:69"); }
    // Follow a binding through assignment patterns and erased TypeScript wrappers.
    if (ts.isArrayLiteralExpression(parent) || ts.isObjectLiteralExpression(parent)
        || ts.isPropertyAssignment(parent) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:371:47")
        || ts.isShorthandPropertyAssignment(parent) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:372:56")) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:372:80"); }
    if ((ts.isParenthesizedExpression(parent) || ts.isAssertionExpression(parent) || ts.isNonNullExpression(parent)
        || ts.isSatisfiesExpression(parent) || ts.isSpreadElement(parent) || ts.isSpreadAssignment(parent))
        && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:375:12")) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:375:42"); }
    return false;
  }
}

function lowerScalarBody(sf, fn, file, entry, formals, {
  receiverFields, receiverGetters, receiverAssembly = [], assembledFields, linked, typeChecker, officialChecker,
} = {}) {
  const bindings = linked?.checker ?? typeChecker;
  const directives = receiverFields && localDirectives(sf, sf);
  const moduleLiterals = new Map();
  function boundModuleLiteral(name) {
    const parent = name.parent;
    const symbol = ts.isShorthandPropertyAssignment(parent) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:388:64")
      ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:389:9") : bindings.getSymbolAtLocation(name);
    return moduleLiterals.get(symbol?.valueDeclaration);
  }
  // A module literal is safe to use at reads only if its binding has no later writes.
  if (!receiverFields && !linked && sf.statements.some(node => !ts.isFunctionDeclaration(node) &&
      !ts.isTypeAliasDeclaration(node) && !ts.isInterfaceDeclaration(node) && !isOfficialNamespaceImport(node)
      && !isLocalExportList(node) && !inertSourceClass(node, bindings)
      && !transparentNativeTextErrorClass(node, bindings) && !addModuleLiterals(node, sf, moduleLiterals))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:395:122"); }
  function moduleLiteralWrite(node) {
    if (ts.isIdentifier(node) && boundModuleLiteral(node) && isWrittenBinding(node)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:399:86"); }
    return ts.forEachChild(node, moduleLiteralWrite);
  }
  const write = moduleLiterals.size && ts.forEachChild(sf, moduleLiteralWrite);
  if (write) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:403:14"); }
  if (fn.asteriskToken) fail('generator entry requires a closed completion contract: ' + entry);
  const asynchronous = fn.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword);
  const declaredReturn = fn.type;
  const returnType = declaredReturn
    ? bindings.getTypeAtLocation(declaredReturn)
    : bindings.getReturnTypeOfSignature(bindings.getSignatureFromDeclaration(fn));
  const orderedMap = !asynchronous && declaredOrderedMap(declaredReturn, bindings);
  const completionType = asynchronous && returnType ? bindings.getAwaitedType(returnType) : returnType;
  const returnDomain = orderedMap ? readonlyMap : completionType && isNullableNumber(completionType)
    ? nullableNumber : resolvedParameter(completionType, bindings);
  if (!orderedMap && !parameter(returnDomain)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:413:80"); }
  const mapEntryArrays = new Map();
  const names = new Map();
  const boundRecords = new Map();
  const bindRecord = record => {
    const existing = boundRecords.get(record.name);
    if (existing) {
      const sameFields = existing.wire === record.wire
        && Array.from(record.fields).every(([name, field]) =>
          recordFieldDomain(existing.fields.get(name)) === recordFieldDomain(field)
          && Boolean(existing.fields.get(name)?.optional) === Boolean(field.optional));
      if (existing.declaration !== record.declaration || !sameFields)
        panic.unexpected("coverage blind spot: frontend/standalone.mjs:326:9");
    } else boundRecords.set(record.name, record);
    for (const argument of record.specialization?.arguments ?? []) {
      if (typeof argument !== 'string') bindRecord(argument);
    }
    for (const field of record.fields.values()) {
      if (typeof field !== 'string' && !field.scalarValue) bindRecord(field);
    }
  };
  const unavailableReceivers = new Set();
  const params = fn.parameters.filter(param => param.name.text !== 'this').map((param, position) => {
    if (formals.has(param.name.text) && callableInput(param, bindings, type => resolvedParameter(type, bindings))) {
      const name = param.name.text;
      unavailableReceivers.add(bindings.getSymbolAtLocation(param.name));
      names.set(name, {name, type: 'opaque-callable'});
      return {publicName: name, name, domain: 'unknown', position, openReference: true};
    }
    const type = param.type ? bindings.getTypeAtLocation(param.type)
      : param.initializer && bindings.getTypeAtLocation(param.name);
    let domain = type?.flags === ts.TypeFlags.Unknown ? 'unknown'
      : type && isNullableNumber(type) ? nullableNumber : resolvedParameter(type, bindings);
    if (param.initializer && type?.isUnion() && type.types.length === 2
        && type.types.some(part => part.flags === ts.TypeFlags.Undefined)) {
      domain = resolvedParameter(type.types.find(part => part.flags !== ts.TypeFlags.Undefined), bindings);
    }
    if (param.initializer && !['number', 'boolean', 'string'].includes(domain))
      panic.unexpected("[盲点暴力改写] JSB standalone:533:7:533:89");
    if (!domain && type?.isUnion() && type.types.length === 2
        && type.types.some(member => member.flags === ts.TypeFlags.Null)
        && type.types.some(member => resolvedParameter(member, bindings) === readonlyVector)
        && unreferencedName(param.name, sf)) domain = nullableVector;
    const record = parameter(domain) ? undefined : declaredRecord(param.type, bindings, param.name.text);
    if (!parameter(domain) && !record) {
      const declared = type && bindings.typeToString(type);
      fail(file + '#' + entry + ': expected declared business scalar or non-null readonly Vector for ' + param.name.text
        + (declared ? ' (declared ' + declared + ')' : panic.unexpected("[盲点暴力改写] JSB standalone:542:54:542:58")));
    }
    const binding = param.name.text;
    names.set(param.name.text, {name: binding, type: record ? record.name : parameter(domain), record});
    const initializer = param.initializer;
    return {publicName: param.name.text, name: binding, domain, position, record, initializer,
      ...(initializer && {
        entryType: parameter(domain) + ' | undefined',
        entryWire: 'union<' + valueType(domain) + '|undefined>',
      }),
    };
  });
  const recordParams = params.filter(param => param.record);
  const inputVectors = new Set(params.filter(param => param.domain === readonlyVector).map(param => param.name));
  qualifyRecords(recordParams.map(param => param.record), source =>
    linked ? linked.sourceLabel(source) ?? fail('lost project type declaration: ' + source.fileName) : file);
  for (const {name, record} of recordParams) {
    names.get(name).type = record.name;
    bindRecord(record);
  }
  const active = new Set([fn]);
  let helperCallBudget = 8_192;
  const consumeHelperCall = (kind, label, depthExceeded = false) => {
    if (--helperCallBudget < 0 || depthExceeded) {
      panic.capacity(kind + ' helper expansion budget exceeded at ' + label, {location: label});
    }
  };
  const checker = officialChecker ?? (linked?.hasOfficial ? linked.checker : undefined);
  const lowerOfficial = checker && standardCalls(checker, fail);
  // Effect classification guards the existing closed initializer subset.
  // It never evaluates an argument or a function body.
  const helpers = new Map(), helperBodies = new Map(), helperSources = new Map();
  const exceptions = new Map();
  const acquired = new WeakMap();
  function requiresAcquisition(node) {
    if (node === null || typeof node !== 'object') return false;
    const known = acquired.get(node);
    if (known !== undefined) return known;
    const needed = node.op === 'source.unavailable_call' || node.op === 'source.clock'
      || node.op === 'throw' || node.op === 'throw_value'
      || (node.op === 'invoke' || node.op === 'invoke_arguments' || node.op === 'invoke_detached')
        && requiresAcquisition(helperBodies.get(node.function)?.body)
      || Object.values(node).some(requiresAcquisition);
    acquired.set(node, needed);
    return needed;
  }
  function scalarAt(node) {
    return scalarType(bindings?.getTypeAtLocation(node));
  }
  function privateRecordFormal(node) {
    const checked = bindings.getTypeAtLocation(node);
    return checked.flags & ts.TypeFlags.Object
      && !(checked.objectFlags & ts.ObjectFlags.Class)
      && !checked.getCallSignatures().length && !bindings.getIndexInfosOfType(checked).length
      && checked.getProperties().length
      && checked.getProperties().every(field => field.declarations?.length
        && !(field.flags & ts.SymbolFlags.Optional) && field.declarations.every(ts.isPropertySignature))
      ? 'data-record' : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:501:25");
  }
  function fieldDomain(node, member) {
    const scalar = scalarAt(node);
    if (scalar || !bindings || member === undefined) return scalar;
    const owner = bindings.getTypeAtLocation(node.expression);
    const property = bindings.getPropertyOfType(owner, member);
    const plainField = declaration => ts.isPropertyAssignment(declaration)
      || ts.isPropertySignature(declaration);
    if (!property?.declarations?.length || property.flags & ts.SymbolFlags.Optional
        || !property.declarations.every(plainField)) return;
    const value = bindings.getTypeAtLocation(node);
    const alternatives = value.isUnion() ? value.types : [value];
    if (alternatives.every(type => type.flags & ts.TypeFlags.Object
        && type.objectFlags & ts.ObjectFlags.Anonymous
        && !type.getCallSignatures().length && !bindings.getIndexInfosOfType(type).length
        && type.getProperties().length
        && type.getProperties().every(field => field.declarations?.length
          // The checker adds undefined-only optional fields to the union arms
          // that omit a sibling arm's property.
          && (!(field.flags & ts.SymbolFlags.Optional)
            || Boolean(bindings.getTypeOfSymbolAtLocation(field, node).flags & ts.TypeFlags.Undefined))
          && field.declarations.every(plainField)))) {
      return 'data-record';
    }
  }
  function scalarType(type) {
    if (!type) panic.unexpected('a checked TypeScript type query must return a type');
    if (type.flags & ts.TypeFlags.NumberLike) return 'number';
    if (type.flags & ts.TypeFlags.BooleanLike) return 'bool';
    if (type.flags & ts.TypeFlags.StringLike) return 'text';
    return parameter(resolvedParameter(type, bindings));
  }
  function scalarResult(type) {
    if (type.flags === ts.TypeFlags.Null || isNullableNumber(type)) return 'number?';
    return scalarType(type);
  }
  const wire = type => type === 'text' || type === 'text?' ? 'text?'
    : type === 'callable?' || type === 'data-record' ? 'ref?' : type === 'number' ? 'decimal'
    : type === 'number?' || type === 'primitive-choice' ? 'ts_unknown_input'
    : type === 'number[]' ? 'vector<decimal>' : type;
  const asDecimal = value => internal('widen_integer', {value});
  const canComparePrimitive = ({type, node}) => ['bool', 'number', 'text', 'primitive-choice'].includes(type)
    || panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:544:8");
  const asPrimitiveChoice = value => value.type === 'primitive-choice' ? value.node
    : internal('as_wide_value', {value: value.node});
  const asUnknownScalar = value => {
    if (['unknown', 'number?', 'primitive-choice'].includes(value.type)) return value.node;
    if (['bool', 'number', 'text', 'text?', 'undefined'].includes(value.type))
      return internal('as_wide_value', {value: value.node});
    panic.unexpected("[盲点暴力改写] JSB standalone:653:remaining");
  };
  const isRecordReference = value => value.record !== undefined
    || value.type === 'data-record' || value.type === 'data-record?';
  const isNullReference = ({node}) => panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:549:39");
  function recordComparison(left, right, different = false) {
    const referencePair = (isRecordReference(left) && (isRecordReference(right) || panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:551:84")))
      || (isRecordReference(right) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:552:39"));
    return referencePair ? internal('local_reference_equal', {
      left: left.node, right: right.node, different,
    }) : undefined;
  }
  function asNullableNumber(value) {
    if (value.type === 'number?') return value.node;
    if (value.type === 'number' || value.node.op === 'const' && value.node.value === null) {
      return internal('as_wide_value', {value: value.node});
    }
    panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:562:5");
  }
  function helperResult(declaration) {
    const type = scalarResult(bindings.getTypeAtLocation(declaration.type));
    if (type) return type;
    if (ts.isTypeLiteralNode(declaration.type) && declaration.type.members.every(member =>
        ts.isPropertySignature(member) && !member.questionToken && ts.isIdentifier(member.name)
        && member.type && scalarAt(member.type))) return 'data-record';
    const checked = declaration.type && bindings?.getTypeAtLocation(declaration.type);
    if (checked?.isUnion() && checked.types.some(t => t.flags & ts.TypeFlags.Null)
        && checked.types.filter(t => !(t.flags & ts.TypeFlags.Null))
          .every(t => bindings.getSignaturesOfType(t, ts.SignatureKind.Call).length === 1)) return 'callable?';
  }
  const acquisitionName = () => `<bound:${localSequence++}>`;
  const variable = name => internal('var', {name});
  const bindingNode = binding => binding.node ?? variable(binding.name);
  const slot = op => internal('const', {type: 'text?', value: textWireValue(op)});
  const concatText = (left, right, displaysNull = false) =>
    internal(displaysNull ? 'text_concat_displaying_null' : 'value.text_concat', {left, right});
  const asConcatOperand = ({type, node}) => {
    if (isTextDomain(type)) return node;
    if (type === 'bool') return internal('if', {cond: node, then: slot('true'), else: slot('false')});
    if (type === 'number') return internal('value.text_from_decimal', {value: node});
    return panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:585:12");
  };
  function closedMethodReceiver(receiver, method) {
    if (!ts.isIdentifier(receiver)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:588:37"); }
    const owner = bindings.getSymbolAtLocation(receiver);
    const declaration = owner?.valueDeclaration;
    if (!declaration || !ts.isVariableDeclaration(declaration) || !declaration.initializer
        || !(declaration.parent.flags & ts.NodeFlags.Const)
        || unwrap(declaration.initializer) !== method.parent
        || method.parent.properties.some(ts.isSpreadAssignment)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:594:66"); }
    // Keep the actual method field. Require the ordinary local record to
    // remain accessible only through reads of its statically named members.
    function escapes(node) {
      if (ts.isIdentifier(node) && node !== declaration.name) {
        const member = node.parent;
        const referenced = ts.isShorthandPropertyAssignment(member) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:600:72")
          ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:601:13") : bindings.getSymbolAtLocation(node);
        if (referenced === owner) return member.expression !== node || member.questionDotToken
          || staticMemberName(member) === undefined || isWrittenBinding(member);
      }
      return ts.forEachChild(node, escapes);
    }
    return !ts.forEachChild(declaration.getSourceFile(), escapes);
  }
  const isNativeUndefined = node => ts.isIdentifier(node) && node.text === 'undefined'
    && !bindings?.getSymbolAtLocation(node)?.declarations?.some(decl => !decl.getSourceFile().isDeclarationFile);
  function lowerVectorEvery(vector, predicate, lower) {
    const callback = unwrap(predicate);
    if (!ts.isArrowFunction(callback) || ts.isBlock(callback.body)
        || callback.parameters.length > 2
        || !callback.parameters.every(param => ts.isIdentifier(param.name) && !param.dotDotDotToken && !param.initializer)
        || scalarAt(callback.body) !== 'bool') return;
    const [item, index] = callback.parameters;
    return {op: 'vector-every', vector: lower(vector), item: item?.name.text,
      index: index?.name.text, predicate: lower(callback.body)};
  }
  const nullableTypeof = candidate => {
    const tested = unwrap(candidate);
    return ts.isTypeOfExpression(tested) && scalarAt(tested.expression) === 'text?'
      ? tested.expression : undefined;
  };
  const lowerCall = (node, lower) => {
    if (ts.isBinaryExpression(node)
        && [ts.SyntaxKind.EqualsEqualsEqualsToken, ts.SyntaxKind.ExclamationEqualsEqualsToken].includes(node.operatorToken.kind)) {
      const left = nullableTypeof(node.left), right = nullableTypeof(node.right);
      const operand = left ?? right;
      const tag = unwrap(left ? node.right : node.left);
      if (operand && ts.isStringLiteralLike(tag) && ['string', 'object'].includes(tag.text)) {
        // Only in the checked text-or-null domain are the two labels complementary.
        const checksText = (tag.text === 'string') === (node.operatorToken.kind === ts.SyntaxKind.EqualsEqualsEqualsToken);
        return {op: 'nullable-text-typeof', value: lower(operand), checksText};
      }
    }
    const typeofOperand = nullableTypeof(node);
    if (typeofOperand) return {op: 'nullable-text-typeof', value: lower(typeofOperand)};
    if (moduleLiterals.size && ts.isIdentifier(node)) {
      const literal = boundModuleLiteral(node);
      if (literal) return literal;
    }
    if (ts.isTemplateExpression(node)) return {op: 'text-template', head: node.head.text,
      spans: node.templateSpans.map(({expression, literal}) => ({value: lower(expression), tail: literal.text}))};
    if (ts.isSatisfiesExpression(node) || ts.isAssertionExpression(node) && ts.isConstTypeReference(node.type))
      return lower(node.expression);
    if (isNativeUndefined(node)) return {op: 'undefined'};
    if (ts.isIdentifier(node)) {
      const narrowed = scalarAt(node);
      if (narrowed) return {op: 'var', name: node.text, narrowed};
    }
    if (ts.isNewExpression(node)) {
      const declaration = localClassAtConstruction(node, node.getSourceFile());
      if (declaration) return {op: 'construct-local-class', declaration};
    }
    if (ts.isArrayLiteralExpression(node) && bindings.isTupleType(bindings.getTypeAtLocation(node))
        && !node.elements.some(ts.isSpreadElement)) {
      if (node.elements.some(ts.isOmittedExpression)) fail('fixed tuple construction cannot omit a literal position');
      return {op: 'array', fixed: true, items: node.elements.map(lower)};
    }
    if (ts.isArrayLiteralExpression(node) && node.elements.some(ts.isSpreadElement)
        && scalarAt(node) === 'number[]') {
      return {op: 'vector-spread', parts: node.elements.map(part => ts.isSpreadElement(part)
        ? {spread: true, value: lower(part.expression)}
        : {spread: false, value: lower(part)})};
    }
    if (ts.isObjectLiteralExpression(node)) {
      return {op: 'make-record', parts: node.properties.map(prop => {
        if (ts.isSpreadAssignment(prop)) return {kind: 'spread', value: lower(prop.expression)};
        if (ts.isShorthandPropertyAssignment(prop) && prop.name.text !== '__proto__')
          return {kind: 'field', name: prop.name.text, value: lower(prop.name)};
        if (!(ts.isPropertyAssignment(prop) || ts.isMethodDeclaration(prop))
            || !(ts.isIdentifier(prop.name) || ts.isStringLiteral(prop.name)) || prop.name.text === '__proto__')
          { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:638:11"); }
        const value = ts.isMethodDeclaration(prop)
          ? {op: 'local-method', declaration: prop, ast: node.getSourceFile()} : lower(prop.initializer);
        return {kind: 'field', name: prop.name.text, value};
      })};
    }
    if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.InKeyword)
      return {op: 'has-field', key: lower(node.left), record: lower(node.right)};
    if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.InstanceOfKeyword
        && ts.isIdentifier(node.right)) {
      const decl = bindings?.getSymbolAtLocation(node.right)?.valueDeclaration;
      if (decl && inertSourceClass(decl)) return {op: 'nominal-test', name: node.right.text, value: lower(node.left)};
    }
    if (ts.isDeleteExpression(node)) {
      const member = unwrap(node.expression);
      const key = staticMemberName(member);
      if (key !== undefined && ts.isIdentifier(member.expression))
        return {op: 'delete-field', record: lower(member.expression), key};
    }
    if (bindings && (ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node))
        && !node.questionDotToken && staticMemberName(node) === 'length') {
      const method = unwrap(node.expression);
      if ((ts.isPropertyAccessExpression(method) || ts.isElementAccessExpression(method))
          && !method.questionDotToken && staticMemberName(method) === 'map') {
        const receiver = unwrap(method.expression);
        // Only the pure parameter read may disappear. The bound method must
        // actually be the standard array method, not an own field named map.
        const param = ts.isIdentifier(receiver) && bindings.getSymbolAtLocation(receiver)?.valueDeclaration;
        const member = param && ts.isParameter(param) && scalarAt(receiver) === 'number[]'
          && bindings.getPropertyOfType(bindings.getTypeAtLocation(receiver), 'map');
        if (member?.declarations?.length && member.declarations.every(declaration =>
          ts.isMethodSignature(declaration) && ts.isInterfaceDeclaration(declaration.parent)
          && ['Array', 'ReadonlyArray'].includes(declaration.parent.name.text)
          && isCompilerLibrary(declaration.getSourceFile().fileName, compilerLibrary))) {
          return {op: 'literal', type: 'number', value: '1'};
        }
      }
    }
    if ((ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node))
        && !node.questionDotToken && staticMemberName(node) === 'length'
        && scalarAt(node.expression) === 'text') {
      return {op: 'text-length', value: lower(node.expression)};
    }
    if (ts.isPropertyAccessExpression(node) && !node.questionDotToken
        && unwrap(node.expression).kind !== ts.SyntaxKind.ThisKeyword) {
      const type = fieldDomain(node, node.name.text);
      if (type) return {op: 'typed-field', record: lower(node.expression),
        key: {op: 'literal', type: 'string', value: textWireValue(node.name.text)}, type, name: node.name.text};
    }
    if (ts.isElementAccessExpression(node) && !node.questionDotToken
        && bindings.isTupleType(bindings.getTypeAtLocation(node.expression))) {
      const member = unwrap(node.argumentExpression);
      const literal = ts.isStringLiteral(member) && /^(0|[1-9][0-9]*)$/.test(member.text)
        ? member.text : exactIntegerLiteral(member, node.getSourceFile());
      const index = literal === undefined ? -1 : Number(literal);
      const tuple = bindings.getTypeAtLocation(node.expression);
      if (!Number.isSafeInteger(index) || index < 0
          || !(tuple.target.elementFlags[index] & ts.ElementFlags.Required)) {
        fail('fixed tuple access requires a literal index of a required position');
      }
      const result = bindings.getTypeAtLocation(node);
      const type = scalarType(result) ?? (bindings.isTupleType(result) ? 'fixed-tuple' : undefined);
      if (!type) fail('fixed tuple position requires a supported checked member type');
      return {op: 'fixed-tuple-at', tuple: lower(node.expression), index, type};
    }
    if (ts.isElementAccessExpression(node) && !node.questionDotToken
        && scalarAt(node.expression) === 'number[]' && scalarAt(node.argumentExpression) === 'number') {
      return {op: 'vector-number-at', vector: lower(node.expression), index: lower(node.argumentExpression)};
    }
    if (ts.isElementAccessExpression(node) && !node.questionDotToken
        && unwrap(node.expression).kind !== ts.SyntaxKind.ThisKeyword) {
      const argument = unwrap(node.argumentExpression);
      // The parser supplies the JS numeric literal's property spelling.
      const numericName = ts.isNumericLiteral(argument) ? argument.text : undefined;
      const type = fieldDomain(node, numericName ?? staticMemberName(node));
      if (type) return {op: 'typed-field', record: lower(node.expression), type, numericName,
        key: numericName === undefined ? lower(node.argumentExpression) : undefined};
    }
    if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken) {
      const optional = unwrap(node.left);
      if (ts.isCallExpression(optional) && optional.questionDotToken && scalarAt(node)) {
        const callee = bindings.getNonNullableType(bindings.getTypeAtLocation(optional.expression));
        const [signature, ...others] = bindings.getSignaturesOfType(callee, ts.SignatureKind.Call);
        const type = signature && scalarResult(bindings.getReturnTypeOfSignature(signature));
        const nullableResult = type === 'number?' && scalarAt(node) === 'number';
        if (!signature || others.length || !nullableResult && !['number', 'bool', 'text'].includes(type))
          { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:689:11"); }
        const calleeOperand = lower(optional.expression);
        const args = optional.arguments.map(argument => {
          if (!ts.isSpreadElement(argument)) return {kind: 'value', value: lower(argument)};
          const spreadType = bindings.getTypeAtLocation(argument.expression);
          const kind = spreadType.flags & ts.TypeFlags.StringLike ? 'spread_text' : 'spread';
          return {kind, value: lower(argument.expression)};
        });
        return {op: 'optional-call-fallback', callee: calleeOperand, args,
          otherwise: lower(node.right), type: scalarAt(node)};
      }
      const member = unwrap(node.left);
      if (ts.isPropertyAccessExpression(member) && member.questionDotToken && scalarAt(node)) {
        const receiverType = bindings.getTypeAtLocation(member.expression);
        const owner = bindings.getNonNullableType(receiverType);
        const field = bindings.getPropertyOfType(owner, member.name.text);
        const fieldType = field && bindings.getTypeOfSymbolAtLocation(field, member);
        if (owner === receiverType && field && !(field.flags & ts.SymbolFlags.Optional)
            && field.declarations?.every(declaration => ts.isPropertySignature(declaration)
              || panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:708:18"))) {
          const type = scalarType(fieldType);
          if (['number', 'bool', 'text'].includes(type)) {
            return {op: 'typed-field', record: lower(member.expression), name: member.name.text, type,
              key: {op: 'literal', type: 'string', value: textWireValue(member.name.text)}};
          }
        }
        const nullableDecimal = fieldType && isNullableNumber(fieldType);
        if (!field || field.flags & ts.SymbolFlags.Optional
          || (!nullableDecimal && !['number', 'bool', 'text'].includes(scalarType(fieldType))))
          panic.unexpected("coverage blind spot: frontend/standalone.mjs:489:11");
        return {op: 'optional-field-fallback', record: lower(member.expression), key: member.name.text,
          nullableDecimal, otherwise: lower(node.right), type: scalarAt(node)};
      }
    }
    const official = lowerOfficial?.(node, lower, (vector, predicate) => {
      const lowered = lowerVectorEvery(vector, predicate, lower);
      if (!lowered) fail('vectorEvery requires a closed Boolean expression callback');
      return lowered;
    }, {standaloneValues: true});
    if (official?.name === 'sameNumber') {
      const [left, right] = official.args;
      return {op: 'same-number', left, right};
    }
    if (official !== undefined) return official;
    const awaited = ts.isAwaitExpression(node);
    const call = awaited ? unwrap(node.expression) : node;
    if (!ts.isCallExpression(call)) return;
    if (!awaited && !call.questionDotToken && ts.isPropertyAccessExpression(call.expression)
        && !call.expression.questionDotToken && bindings
        && libraryDeclaration(bindings.getResolvedSignature(call)?.getDeclaration())) {
      const {expression: owner, name} = call.expression;
      if (name.text === 'every' && scalarAt(owner) === 'number[]' && call.arguments.length === 1) {
        const every = lowerVectorEvery(owner, call.arguments[0], lower);
        if (every) return every;
      }
    }
    if (bindings && !call.arguments.some(ts.isSpreadElement)) {
      const callee = unwrap(call.expression);
      const prop = ts.isPropertyAccessExpression(callee) ? callee.name
        : ts.isElementAccessExpression(callee) && ts.isStringLiteral(callee.argumentExpression)
          ? callee.argumentExpression : undefined;
      const receiver = prop && unwrap(callee.expression);
      const owner = receiver && ts.isIdentifier(receiver) && bindings.getSymbolAtLocation(receiver);
      const parameterReceiver = owner && unavailableReceivers.has(owner);
      const signature = (receiver || ts.isIdentifier(callee)) && bindings.getResolvedSignature(call);
      const declaration = signature?.getDeclaration();
      const nonnull = expression => {
        const type = bindings.getTypeAtLocation(expression);
        return !(type.flags & (ts.TypeFlags.Any | ts.TypeFlags.Unknown | ts.TypeFlags.Never))
          && bindings.getNonNullableType(type) === type;
      };
      const directDispatch = (!callee.questionDotToken || nonnull(receiver))
        && (!call.questionDotToken || nonnull(callee));
      if (!awaited && prop && !callee.questionDotToken && !call.questionDotToken
          && declaration && ts.isMethodDeclaration(declaration)
          && ts.isObjectLiteralExpression(declaration.parent)
          && closedMethodReceiver(receiver, declaration)) {
        const type = scalarResult(bindings.getReturnTypeOfSignature(signature));
        return {op: 'local-method-call', receiver: lower(receiver), name: prop.text, type,
          args: call.arguments.map(arg => ({kind: 'value', value: lower(arg)}))};
      }
      const opaqueMethod = parameterReceiver && declaration && !declaration.body;
      if (directDispatch && (opaqueMethod || libraryDeclaration(declaration))) {
        const checked = bindings.getTypeAtLocation(node);
        const resolved = opaqueMethod && checked.flags === ts.TypeFlags.Unknown
          ? 'unknown' : resolvedParameter(checked, bindings);
        const type = parameter(resolved);
        // A compiler global namespace is a binding, not a receiver value.
        const global = owner?.declarations?.some(decl =>
          ts.isVariableDeclaration(decl) && ts.isSourceFile(decl.parent.parent.parent)
          && libraryDeclaration(decl));
        if (['number', 'bool', 'text', 'text?', 'unknown'].includes(type)) {
          const source = node.getSourceFile();
          const label = linked ? linked.sourceLabel(source) : file;
          if (label === undefined) panic.unreachable('linked call source is absent from the checked project graph');
          const at = source.getLineAndCharacterOfPosition(node.getStart(source));
          const atEntry = opaqueMethod ? label + '#' + entry + (awaited ? ':await' : ':call') : label;
          return {op: 'unavailable-call', type, location: `${atEntry}:${at.line + 1}:${at.character + 1}`,
            target: opaqueMethod ? receiver.text + '.' + prop.text : callee.getText(source), operands: [...(!receiver || global ? [] : [lower(receiver)]), ...call.arguments.map(lower)]};
        }
      }
    }
    const callee = unwrap(call.expression);
    const plainName = !call.questionDotToken && ts.isIdentifier(callee);
    const bound = plainName ? linked?.helper(callee) : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:798:56");
    const localDeclaration = plainName ? bindings?.getSymbolAtLocation(callee)?.valueDeclaration : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:799:100");
    const localFunction = localDeclaration && ts.isFunctionDeclaration(localDeclaration)
      && localDeclaration.body && localDeclaration.getSourceFile() === sf;
    if (awaited && !localFunction && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:802:38")) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:802:46"); }
    let args;
    if (plainName) {
      args = call.arguments.map(a => ts.isSpreadElement(a) ? {kind: 'spread', value: lower(a.expression)}
        : {kind: 'value', value: lower(a)});
      if (!bound && localDeclaration && ts.isVariableDeclaration(localDeclaration) && localDeclaration.initializer
          && ts.isArrowFunction(unwrap(localDeclaration.initializer)))
        return {op: 'closure-call', name: callee.text, args};
    }
    let source;
    if (localFunction) {
      source = {declaration: localDeclaration, ast: sf, label: file};
    } else {
      if (!linked) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:815:20"); }
      if (!bound) panic.unexpected("coverage blind spot: frontend/standalone.mjs:551:17");
      const {declaration, origin, name = declaration.name?.text} = bound;
      source = {declaration, ast: origin.ast, label: origin.name + '#' + name, kind: 'linked'};
    }
    return {op: 'source-call', ...source, args, awaited};

  };
  // Keep each admitted receiver initializer, including unused fields, in
  // source order. A read refers to its acquired slot, never a copied expression.
  const initializerValues = new Map(), startup = [];
  let localSequence = 0;
  for (const initializer of receiverAssembly) {
    const lowerStartup = (node, lower) => {
      const field = node.questionDotToken ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:829:45") : staticMemberName(node);
      if (field !== undefined) {
        const root = unwrap(node.expression);
        const owner = ts.isIdentifier(root) && bindings.getSymbolAtLocation(root)?.valueDeclaration;
        const source = owner && owner.end < initializer.getStart(sf) && assembledFields.get(owner)?.get(field);
        const acquired = source && initializerValues.get(source);
        if (acquired) return {op: 'startup-field', type: acquired.type, name: acquired.node.name};
      }
      return lowerCall(node, lower);
    };
    const value = emitOperand(lowerExpression(initializer, sf, lowerStartup), new Map());
    if (!['number', 'bool', 'text', 'text?', 'number[]', 'fixed-tuple'].includes(value.type)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:840:80"); }
    if (requiresAcquisition(value.node)) {
      const {line, character} = sf.getLineAndCharacterOfPosition(initializer.getStart(sf));
      fail(`${file}:${line + 1}:${character + 1}: object receiver initializer must complete normally without observable effects`);
    }
    const name = acquisitionName();
    startup.push({op: 'let', name, value: value.node});
    initializerValues.set(initializer, {type: value.type, node: internal('var', {name})});
  }
  // Describe the actual closure: captured slots first, then invocation
  // arguments. The engine acquires, allocates and calls it, not this adapter.
  function lowerClosedCallable(callable, lexical, ast, entryScope = false) {
    const getter = ts.isGetAccessorDeclaration(callable);
    const method = getter || ts.isMethodDeclaration(callable);
    const returned = scalarResult(method
      ? bindings.getReturnTypeOfSignature(bindings.getSignatureFromDeclaration(callable))
      : bindings.getTypeAtLocation(callable.body));
    const scalarDomains = ['number', 'bool', 'text', 'text?'];
    if (!callable.body || !method && ts.isBlock(callable.body)
        || (returned !== 'number?' && !scalarDomains.includes(returned))
        || callable.asteriskToken || ((callable.modifiers) == null ? undefined : panic.unexpected("coverage blind spot: d299060b0:tools/frontend/standalone.mjs:856:56")))
      { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:861:7"); }
    const scoped = new Map(method ? [] : lexical), captures = new Map();
    for (const [name, binding] of lexical) {
      if (binding.record || binding.type === 'number?' || binding.type === 'primitive-choice'
          || scalarDomains.includes(binding.type)
          || panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:866:14")) {
        captures.set(binding.name, ((binding.record) == null ? undefined : panic.unexpected("coverage blind spot: d299060b0:tools/frontend/standalone.mjs:863:50")) ?? wire(binding.type));
        scoped.set(name, binding);
      }
    }
    if (entryScope && !getter) {
      for (const binding of initializerValues.values()) captures.set(binding.node.name, wire(binding.type));
    }
    const supplied = [];
    for (const formal of callable.parameters) {
      const scalar = scalarAt(formal.name);
      const type = scalarDomains.includes(scalar) ? scalar : privateRecordFormal(formal.name);
      if (!ts.isIdentifier(formal.name) || formal.name.text === 'this'
          || formal.initializer || formal.questionToken || formal.dotDotDotToken
          || !type)
        { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:881:9"); }
      const name = acquisitionName();
      supplied.push({name, type: wire(type)});
      scoped.set(formal.name.text, {name, type});
    }
    let body;
    if (method) {
      body = lowerHelperBody(callable, ast, scoped, returned, [], getter && entryScope);
    } else {
      const value = emitOperand(lowerExpression(callable.body, ast, lowerCall), scoped, entryScope);
      body = returned === 'number?' ? asNullableNumber(value) : value.node;
    }
    if (entryScope && getter) {
      // Receiver startup slots are referred to only by generated var nodes.
      // Inspect expression children too: invoke arguments and closure captures
      // can carry the actual outer slot into a nested call.
      const used = new Set(), visited = new WeakSet();
      const collect = node => {
        if (!node || typeof node !== 'object' || visited.has(node)) return;
        visited.add(node);
        if (node.op === 'var') used.add(node.name);
        else Object.values(node).forEach(collect);
      };
      collect(body);
      for (const binding of initializerValues.values()) {
        if (!used.has(binding.node.name)) continue;
        if (binding.type === 'fixed-tuple')
          fail('receiver getter capture of a fixed tuple is not yet supported');
        captures.set(binding.node.name, wire(binding.type));
      }
    }
    const params = [...Array.from(captures, ([name, type]) => ({name, type})), ...supplied];
    const key = (method ? 'method_' : 'arrow_') + helperBodies.size;
    const sourceFile = key + '.ts';
    helperSources.set(sourceFile, ast.text);
    helperBodies.set(key, {params, returns: wire(returned),
      origin: {path: sourceFile, excerpt: callable.getText(ast)}, body});
    const unusedTail = callable.parameters.length - 1
      - callable.parameters.findLastIndex(formal => !unreferencedName(formal.name, callable));
    return {returned, node: internal('allocate_closure', {
      function: key, captures: [...captures.keys()].map(variable),
      ...(callable.parameters.length ? {arity: callable.parameters.length} : {}),
      ...(unusedTail ? {unused_tail: unusedTail} : {}),
    })};
  }
  function lowerNullableCallable(expression, lexical, ast) {
    const source = unwrap(expression);
    if (source.kind === ts.SyntaxKind.NullKeyword) return internal('const', {type: 'ref?', value: null});
    if (ts.isArrowFunction(source)) return lowerClosedCallable(source, lexical, ast).node;
    if (ts.isConditionalExpression(source)) {
      let condition = emitOperand(lowerExpression(source.condition, ast, lowerCall), lexical);
      if (condition.type === 'number') {
        const zero = asDecimal(internal('const', {type: 'number', value: '0'}));
        condition = {type: 'bool', node: internal('exact_decimal_binary', {operator: 'Ne', left: condition.node, right: zero})};
      }
      if (condition.type !== 'bool') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:917:38"); }
      return internal('if', {
        cond: condition.node,
        then: lowerNullableCallable(source.whenTrue, lexical, ast),
        else: lowerNullableCallable(source.whenFalse, lexical, ast),
      });
    }
    const bound = emitOperand(lowerExpression(source, ast, lowerCall), lexical);
    if (bound.type !== 'callable?') panic.unexpected("coverage blind spot: frontend/standalone.mjs:620:37");
    return bound.node;
  }
  function narrowDefined(value, type) {
    if (type === 'number' && value.type === 'number?')
      return {type, node: internal('value.narrow_nullable_decimal', {value: value.node})};
    if (['text', 'bool', 'number'].includes(type) && value.type === type + ' | undefined')
      return {type, node: internal('narrow_defined', {value: value.node, returns: wire(type)})};
    return value;
  }
  function optionalMember(value, name, field) {
    // A missing key produces undefined without performing a field projection.
    const present = internal('value.has_data_field', {value, key: slot(name)});
    const read = internal('value.field', {value, name});
    const mayBeUndefined = field.name.split(' | ').includes('undefined');
    const returns = mayBeUndefined ? field.wire : `union<${field.wire}|undefined>`;
    const widen = value => internal('widen_union', {value, returns});
    return {type: mayBeUndefined ? field.name : field.name + ' | undefined',
      optionalMember: {present, read, mayBeUndefined},
      node: internal('if', {cond: present, then: mayBeUndefined ? read : widen(read),
        else: widen(internal('value.undefined'))})};
  }
  function emitOperand(expr, lexical = names, entryScope = lexical === names, unobservedAsync = false) {
    const lowerChild = child => emitOperand(child, lexical, entryScope);
    if (expr.op === 'startup-field') return {type: expr.type, node: variable(expr.name)};
    if (expr.op === 'undefined') return {type: 'undefined', node: internal('value.undefined')};
    if (expr.op === 'local-method') {
      const {node} = lowerClosedCallable(expr.declaration, lexical, expr.ast, entryScope);
      return {type: 'local-closure', node};
    }
    if (expr.op === 'make-record') return {type: 'data-record', node: internal('value.data_record', {
      parts: expr.parts.map(part => ({...part, value: lowerChild(part.value).node})),
    })};
    if (expr.op === 'construct-local-class') {
      const {name, values} = localClassFields(expr.declaration, 'local class');
      return {type: 'data-record', node: internal('value.data_record', {
        nominal: name,
        parts: [...values].map(([field, value]) => ({kind: 'field', name: field, value})),
      })};
    }
    if (expr.op === 'nullable-text-typeof') {
      const operand = lowerChild(expr.value);
      expectCondition(operand.type === 'text?', 'nullable text typeof requires checked nullable text');
      const name = acquisitionName();
      const text = internal('native_type_tag_test', {name, tag: 'string'});
      const type = expr.checksText === undefined ? 'text' : 'bool';
      const body = type === 'text' ? internal('if', {cond: text, then: slot('string'), else: slot('object')})
        : expr.checksText ? text : internal('not', {value: text});
      return {type, node: internal('value.let', {name, initializer: operand.node, returns: wire(type), body})};
    }
    if (expr.op === 'text-length') {
      return {type: 'number', node: asDecimal(internal('value.text_utf16_length', {
        value: lowerChild(expr.value).node,
      }))};
    }
    if (expr.op === 'typed-field') {
      const record = lowerChild(expr.record);
      if (expr.numericName !== undefined && record.type === 'data-record') {
        return {type: expr.type, node: internal('value.field', {value: record.node, name: expr.numericName})};
      }
      const key = expr.key && lowerChild(expr.key);
      const name = expr.name ?? (expr.key?.op === 'literal' && typeof expr.key.value === 'string'
        ? expr.key.value : undefined);
      const declared = name === undefined ? undefined : record.record?.fields.get(name);
      if (declared?.optional) return narrowDefined(optionalMember(record.node, name, declared), expr.type);
      if (key?.type !== 'text') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:957:33"); }
      const node = expr.name === undefined
        ? internal('value.field_at', {value: record.node, key: key.node})
        : internal('value.field', {value: record.node, name: expr.name});
      if (declared === nullableNumber)
        return narrowDefined({type: 'number?', node}, expr.type);
      // A bound vector length is an acquired integer proof. Widen the
      // value type to the TS number contract without changing that proof.
      return {type: expr.type, node: record.type === 'number[]' && expr.name === 'length'
        ? asDecimal(node) : node};
    }
    if (expr.op === 'has-field' || expr.op === 'delete-field') {
      const record = lowerChild(expr.record);
      const declaredPresence = expr.op === 'has-field' && boundRecords.has(record.type);
      if (record.type !== 'data-record' && !declaredPresence) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:969:63"); }
      return {type: 'bool', node: internal(expr.op === 'has-field' ? 'value.has_data_field' : 'value.delete_data_field', {
        value: record.node, key: expr.op === 'has-field' ? lowerChild(expr.key).node : slot(expr.key),
      })};
    }
    if (expr.op === 'nominal-test') {
      const record = lowerChild(expr.value);
      return {type: 'bool', node: internal('nominal_type_test', {value: record.node, accepted: [expr.name]})};
    }
    if (expr.op === 'optional-field-fallback') {
      const record = lowerChild(expr.record);
      if (!boundRecords.has(record.type) && (record.type !== 'data-record?' || expr.nullableDecimal))
        { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:981:9"); }
      const fallback = lowerChild(expr.otherwise);
      const name = acquisitionName(), acquired = variable(name);
      const field = internal('value.field', {value: acquired, name: expr.key});
      const present = internal('reference_present', {value: acquired});
      // Preserve the receiver acquisition and both lazy arms.
      const absent = expr.nullableDecimal ? internal('const', {type: 'decimal?', value: null}) : fallback.node;
      const selected = internal('if', {cond: present, then: field, else: absent});
      const result = expr.nullableDecimal
        ? internal('value.decimal_null_fallback', {value: selected, fallback: fallback.node}) : selected;
      return {type: expr.type, node: internal('action', {
        returns: wire(expr.type), steps: [{op: 'let', name, value: record.node}, {op: 'return', value: result}],
      })};
    }
    const argumentsFor = args => args.map(arg => ({kind: arg.kind, value: lowerChild(arg.value).node}));
    if (expr.op === 'local-method-call') {
      const receiver = lowerChild(expr.receiver);
      if (receiver.type !== 'data-record') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:998:44"); }
      return {type: expr.type, node: internal('invoke_closure', {
        callee: internal('value.field', {value: receiver.node, name: expr.name}),
        arguments: argumentsFor(expr.args), missing: 'TypeError', returns: wire(expr.type),
      })};
    }
    if (expr.op === 'optional-call-fallback') {
      const callee = lowerChild(expr.callee);
      if (!['callable?', 'local-closure'].includes(callee.type)) panic.unexpected("coverage blind spot: frontend/standalone.mjs:669:66");
      return {type: expr.type, node: internal('optional_closure', {
        callee: callee.node, arguments: argumentsFor(expr.args), fallback: lowerChild(expr.otherwise).node, returns: wire(expr.type),
      })};
    }
    if (expr.op === 'closure-call') {
      const binding = lexical.get(expr.name);
      if (!binding?.closureReturn) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1013:36"); }
      return {type: binding.closureReturn, node: internal('invoke_closure', {
        callee: variable(binding.name), arguments: argumentsFor(expr.args),
        missing: 'TypeError', returns: wire(binding.closureReturn),
      })};
    }
    if (expr.op === 'source-call') {
      const {declaration, ast, label, kind = 'local'} = expr;
      if (active.has(declaration)) fail('local helper needs a closed finite call graph');
      consumeHelperCall(kind, label, kind === 'linked' && active.size >= 128);
      const useFulfillment = expr.awaited || unobservedAsync;
      if (declaration.asteriskToken
          || !useFulfillment && declaration.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword))
        { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1026:9"); }
      const args = argumentsFor(expr.args);
      const fulfillment = useFulfillment && declaration.type
        && bindings.getAwaitedType(bindings.getTypeAtLocation(declaration.type));
      const returned = useFulfillment ? fulfillment && scalarResult(fulfillment) : helperResult(declaration);
      if (!returned) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1031:22"); }
      let key = helpers.get(declaration);
      const defaults = [], formals = [], patterns = [];
      const scope = new Map();
      for (let i = 0; i < declaration.parameters.length; i++) {
        const param = declaration.parameters[i];
        const destructured = ts.isObjectBindingPattern(param.name) && ts.isBlock(declaration.body);
        const type = scalarAt(param.type) ?? privateRecordFormal(param.name);
        if (!type || param.questionToken || param.dotDotDotToken
            || !ts.isIdentifier(param.name) && (!destructured || type !== 'data-record')
            || param.initializer && (destructured || patterns.length))
          { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1042:11"); }
        const name = 'arg_' + i;
        if (param.initializer) {
          active.add(declaration);
          let lowered;
          try { lowered = emitOperand(lowerExpression(param.initializer, ast, lowerCall), scope); }
          finally { active.delete(declaration); }
          expectCondition(lowered.type === type, 'unexpected lowered type');
          defaults.push([i, lowered.node]);
        }
        formals.push({name, type: wire(type)});
        if (destructured) patterns.push({pattern: param.name, name});
        else scope.set(param.name.text, {name, type});
      }
      if (key === undefined) {
        key = 'helper_' + helpers.size;
        helpers.set(declaration, key);
        active.add(declaration);
        try {
          const body = lowerHelperBody(declaration, ast, scope, returned, patterns);
          const sourceFile = key + '.ts';
          helperSources.set(sourceFile, ast.text);
          helperBodies.set(key, {params: formals, returns: wire(returned),
            origin: {path: sourceFile, excerpt: declaration.getText(ast)}, body});
        } finally { active.delete(declaration); }
      }
      return {type: returned, node: internal('invoke_arguments', {function: key, arguments: args, defaults})};
    }
    if (expr.op === 'unavailable-call') {
      const operands = expr.operands.map(lowerChild);
      return {type: expr.type, node: internal('source.unavailable_call', {
        location: expr.location, target: expr.target, returns: wire(expr.type),
        operands: operands.map(value => value.node),
      })};
    }
    if (expr.op === 'var') {
      const binding = lexical.get(expr.name);
      if (!binding) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1079:21"); }
      expectCondition(!binding.node, 'unexpected bound vector node');
      return narrowDefined({type: binding.type, record: binding.record,
        node: internal('var', {name: binding.name})}, expr.narrowed);
    }
    if (expr.op === 'literal' && (expr.type === 'boolean' || expr.type === 'number')) {
      const type = scalar(expr.type);
      const node = expr.decimal
        ? internal('const', {type: 'decimal', value: expr.decimal})
        : internal('const', {type, value: expr.value});
      return {type, node: type === 'number' && !expr.decimal ? asDecimal(node) : node};
    }
    if (expr.op === 'literal' && expr.type === 'string')
      return {type: 'text', node: internal('const', {type: 'text?', value: expr.value})};
    if (expr.op === 'literal' && expr.type === 'null')
      return {type: 'text?', node: internal('const', {type: 'text?', value: null})};
    if (expr.op === 'official-call') {
      if (expr.name === 'currentTimeMillis' && expr.args.length === 0) {
        // Link-time expression substitution can duplicate or erase a helper
        // argument. Don't lower observations through that pure path.
        return {type: 'number', node: asDecimal(internal('source.clock'))};
      }
      if (expr.name === 'round') {
        return {type: 'number', node: internal('decimal_round', {
          value: lowerChild(expr.args[0]).node,
          scale: lowerRoundScale(expr.scale, condition => lowerChild(condition).node),
          mode: expr.mode,
        })};
      }
      const args = expr.args.map(lowerChild);
      if (expr.name === 'min' || expr.name === 'max') {
        const [left, right] = args;
        const leftName = acquisitionName(), rightName = acquisitionName();
        const lhs = variable(leftName), rhs = variable(rightName);
        const selected = internal('if', {
          cond: internal('exact_decimal_binary', {operator: expr.name === 'min' ? 'Lt' : 'Gt',
            left: lhs, right: rhs}),
          then: lhs, else: rhs,
        });
        return {type: 'number', node: internal('value.let', {
          name: leftName, initializer: left.node, returns: 'decimal',
          body: internal('value.let', {
            name: rightName, initializer: right.node, returns: 'decimal', body: selected,
          }),
        })};
      }
      if (expr.name === 'vectorConcat' || expr.name === 'vectorAt') {
        const vectorAt = expr.name === 'vectorAt';
        const vectorOperand = (operand, tupleLength) => {
          if (operand.type === 'number[]') return operand.node;
          if (operand.type !== 'fixed-tuple' || tupleLength === undefined)
            fail('N.' + expr.name + ' requires an acquired dense numeric vector');
          const name = acquisitionName();
          // The checker proved that every position is present and numeric.
          // Acquire the whole source tuple before projecting the positions.
          return internal('value.let', {name, initializer: operand.node, returns: wire('number[]'),
            body: internal('value.number_vector', {items: Array.from({length: tupleLength}, (_, index) =>
              internal('value.tuple_at', {value: variable(name), index}))})});
        };
        const left = vectorOperand(args[0], expr.tupleLengths[0]);
        const right = vectorAt ? args[1].node : vectorOperand(args[1], expr.tupleLengths[1]);
        const leftName = acquisitionName(), rightName = acquisitionName();
        const type = vectorAt ? 'number' : 'number[]';
        // Stop on an abrupt operand before entering the vector operation,
        // which consumes only already acquired values.
        const body = vectorAt ? internal('value.vector_number_at', {
          vector: variable(leftName), index: variable(rightName),
        }) : internal('value.vector_concat', {parts: [variable(leftName), variable(rightName)]});
        return {type, node: internal('value.let', {
          name: leftName, initializer: left, returns: wire(type),
          body: internal('value.let', {name: rightName, initializer: right, returns: wire(type), body}),
        })};
      }
      if (expr.name === 'length') {
        const [sequence] = args;
        if (sequence.type === 'number[]') {
          return {type: 'number', node: asDecimal(internal('value.field', {
            value: sequence.node, name: 'length',
          }))};
        }
        if (sequence.type === 'fixed-tuple' && expr.fixedLength !== undefined) {
          // The tuple's required shape proves the count, but the actual
          // argument (including effectful members) must still be acquired.
          return {type: 'number', node: internal('value.let', {
            name: acquisitionName(), initializer: sequence.node, returns: 'decimal',
            body: asDecimal(internal('const', {type: 'number', value: String(expr.fixedLength)})),
          })};
        }
        fail('N.length requires an acquired dense numeric vector or a proved fixed tuple');
      }
      if (expr.name === 'multiply') {
        return {type: 'number', node: internal('exact_decimal_binary', {
          operator: 'Mul', left: args[0].node, right: args[1].node,
        })};
      }
      if (expr.name === 'trim' && args.length === 1 && ['text', 'text?'].includes(args[0].type))
        return {type: args[0].type, node: internal('value.text_trim', {value: args[0].node})};
      if (expr.name === 'defaultIfBlank' && args.length === 2 && ['text', 'text?'].includes(args[0].type)
          && args[1].type === 'text')
        return {type: 'text', node: internal('value.text_default_if_blank', {value: args[0].node, fallback: args[1].node})};
      panic.unexpected("coverage blind spot: frontend/standalone.mjs:795:125");
    }
    if (expr.op === 'text-template') {
      let node = expr.head ? slot(expr.head) : undefined;
      const append = next => { node = node === undefined ? next : concatText(node, next); };
      for (const {value, tail} of expr.spans) {
        const acquired = lowerChild(value);
        const piece = asConcatOperand(acquired);
        if (piece === undefined) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1114:34"); }
        append(acquired.type === 'text?' ? concatText(slot(''), piece, true) : piece);
        if (tail) append(slot(tail));
      }
      return {type: 'text', node};
    }
    if (expr.op === 'boolean-not') {
      const operand = lowerChild(expr.operand);
      const nullableNot = testPresent => {
        const name = acquisitionName(), acquired = variable(name);
        return internal('value.let', {name, initializer: operand.node, returns: 'bool',
          body: internal('if', {
            cond: internal('reference_present', {value: acquired}),
            then: testPresent(acquired),
            else: internal('const', {type: 'bool', value: true}),
          }),
        });
      };
      if (operand.type === 'number' || operand.type === 'number?') {
        const zero = asDecimal(internal('const', {type: 'number', value: '0'}));
        const isZero = left => internal('exact_decimal_binary', {operator: 'Eq', left, right: zero});
        const node = operand.type === 'number' ? isZero(operand.node)
          : nullableNot(acquired => isZero(internal('value.decimal_null_fallback', {value: acquired, fallback: zero})));
        return {type: 'bool', node};
      }
      if (isTextDomain(operand.type)) {
        const empty = slot('');
        const isEmpty = left => internal('value.text_equal', {left, right: empty});
        return {type: 'bool', node: operand.type === 'text' ? isEmpty(operand.node) : nullableNot(isEmpty)};
      }
      if (operand.type !== 'bool') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1126:36"); }
      return {type: 'bool', node: internal('not', {value: operand.node})};
    }
    if (expr.op === 'binary' && ['??', '||', '&&'].includes(expr.operator)) {
      const left = lowerChild(expr.left);
      if (expr.operator === '??' && left.type === 'number') return left;
      const right = lowerChild(expr.right);
      if (expr.operator === '??' && left.optionalMember && left.type === right.type + ' | undefined') {
        const {present, read, mayBeUndefined} = left.optionalMember;
        const value = mayBeUndefined ? internal('if', {cond: internal('value.is_undefined', {value: read}),
          then: right.node, else: internal('narrow_defined', {value: read, returns: wire(right.type)})}) : read;
        return {type: right.type, node: internal('if', {cond: present, then: value, else: right.node})};
      }
      if (expr.operator === '??' && left.type === 'number?' && right.type === 'number') {
        return {type: 'number', node: internal('value.decimal_null_fallback', {
          value: left.node, fallback: right.node,
        })};
      }
      if (expr.operator === '??' && isTextDomain(left.type) && isTextDomain(right.type)) {
        return {type: right.type, node: internal('value.text_null_fallback', {
          value: left.node, fallback: right.node,
        })};
      }
      if (expr.operator === '||' && isTextDomain(left.type) && isTextDomain(right.type)) {
        // Keep the left operand as one acquisition. The engine chooses
        // whether to evaluate the fallback and returns the selected value.
        const name = acquisitionName();
        const acquired = internal('var', {name});
        const eq = value => internal('value.text_equal', {left: acquired,
          right: internal('const', {type: 'text?', value})});
        const cond = left.type === 'text?'
          ? internal('if', {cond: eq(null), then: internal('const', {type: 'bool', value: true}), else: eq('')})
          : eq('');
        return {type: right.type, node: internal('action', {returns: 'text?', steps: [
          {op: 'let', name, value: left.node},
          {op: 'return', value: internal('if', {cond, then: right.node, else: acquired})},
        ]})};
      }
      if (expr.operator === '&&' && left.type === 'number' && right.type === 'number') {
        const name = acquisitionName(), acquired = variable(name);
        const zero = asDecimal(internal('const', {type: 'number', value: '0'}));
        const cond = internal('exact_decimal_binary', {operator: 'Eq', left: acquired, right: zero});
        return {type: 'number', node: internal('action', {returns: wire('number'), steps: [
          {op: 'let', name, value: left.node},
          {op: 'return', value: internal('if', {cond, then: zero, else: right.node})},
        ]})};
      }
      if (expr.operator === '??') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1162:35"); }
      if (left.type !== 'bool' || right.type !== 'bool') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1163:58"); }
      const and = expr.operator === '&&';
      const literal = internal('const', {type: 'bool', value: !and});
      return {type: 'bool', node: internal('if', {
        cond: left.node, then: and ? right.node : literal, else: and ? literal : right.node,
      })};
    }
    if (expr.op === 'binary' && Object.hasOwn(numericOperators, expr.operator)) {
      const [type, operator, negate] = numericOperators[expr.operator];
      const left = lowerChild(expr.left), right = lowerChild(expr.right);
      if (operator === 'eq') {
        const other = left.node.op === 'value.undefined' ? right
          : right.node.op === 'value.undefined' ? left : undefined;
        if (other?.optionalMember) {
          // An absent key compares equal to undefined without a field
          // read. Keep the predicate inside the actual record's presence
          // guard rather than comparing with a choice of unprotected values.
          const {present, read, mayBeUndefined} = other.optionalMember;
          const equal = mayBeUndefined ? internal('if', {cond: present,
            then: internal('value.is_undefined', {value: read}),
            else: internal('const', {type: 'bool', value: true})}) : internal('not', {value: present});
          return {type: 'bool', node: negate ? internal('not', {value: equal}) : equal};
        }
        if (other && (
          ['number', 'number?', 'bool', 'text', 'text?', 'unknown', 'undefined'].includes(other.type)
          || other.type.split(' | ').includes('undefined')
        )) {
          const equal = internal('value.is_undefined', {value: other.node});
          return {type: 'bool', node: negate ? internal('not', {value: equal}) : equal};
        }
        const isNull = operand => operand.node.op === 'const' && operand.node.value === null;
        const acquiredNumber = left.type === 'number?' && isNull(right) ? left
          : right.type === 'number?' && isNull(left) ? right : undefined;
        if (acquiredNumber) {
          const present = internal('reference_present', {value: acquiredNumber.node});
          return {type: 'bool', node: negate ? present : internal('not', {value: present})};
        }
      }
      const reference = operator === 'eq' && recordComparison(left, right, negate);
      if (reference) return {type: 'bool', node: reference};
      if (operator === 'eq' && (left.type === 'primitive-choice' || right.type === 'primitive-choice')
          && canComparePrimitive(left) && canComparePrimitive(right)) {
        const equal = internal('native_primitive_equal', {
          left: asPrimitiveChoice(left), right: asPrimitiveChoice(right),
        });
        return {type: 'bool', node: negate ? internal('not', {value: equal}) : equal};
      }
      // Native text concatenation uses the two acquired values in source
      // order. The exact-number path below never handles coercion.
      if (operator === 'add' && (left.type === 'text' || right.type === 'text')) {
        const lhs = asConcatOperand(left), rhs = asConcatOperand(right);
        if (lhs !== undefined && rhs !== undefined) return {
          type: 'text', node: concatText(lhs, rhs, left.type === 'text?' || right.type === 'text?'),
        };
      }
      // Negating an ordered comparison is valid on exact business numbers,
      // not on unrestricted JS values (which may include NaN or coercion).
      const numberPair = left.type === 'number' && right.type === 'number';
      const booleanEquality = operator === 'eq' && left.type === 'bool' && right.type === 'bool';
      const textEquality = operator === 'eq' && [left.type, right.type].every(isTextDomain);
      const [wide, literal] = left.type === 'unknown' ? [left, right] : [right, left];
      const wideTextEquality = operator === 'eq' && wide.type === 'unknown' && wide.node.op === 'var'
        && literal.type === 'text' && literal.node.op === 'const';
      if (!numberPair && !booleanEquality && !textEquality && !wideTextEquality) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1198:82"); }
      // Native JS primitive text equality does not share Java object-identity
      // semantics. Its operands are still acquired in source order.
      const args = {left: left.node, right: right.node};
      if (numberPair) {
        const comparison = ({'>=': 'ge', '<=': 'le', '!==': 'ne'})[expr.operator] ?? operator;
        const exact = {add: 'Add', sub: 'Sub', mul: 'Mul', eq: 'Eq', ne: 'Ne',
          lt: 'Lt', le: 'Le', gt: 'Gt', ge: 'Ge'}[comparison];
        return {type, node: internal('exact_decimal_binary', {operator: exact, ...args})};
      }
      const node = wideTextEquality ? internal('wide_text_equal', {value: wide.node, text: literal.node})
        : internal(textEquality ? 'value.text_equal' : operator, args);
      return {type, node: negate ? internal('not', {value: node}) : node};
    }
    if (expr.op === 'read') {
      const [name, field] = expr.target;
      if (name === 'this') {
        if (!(entryScope && receiverFields))
          fail('entry receiver field is not a proved acquired scalar: ' + expr.target.join('.'));
        const getter = expr.target.length === 2 && receiverGetters?.get(field);
        if (getter) {
          if (active.has(getter)) fail('receiver getter needs a closed finite call graph');
          consumeHelperCall('getter', file + '#' + field, active.size >= 128);
          active.add(getter);
          try {
            const {returned, node} = lowerClosedCallable(getter, new Map(), sf, true);
            return {type: returned, node: internal('invoke', {function: node.function, args: node.captures})};
          } finally { active.delete(getter); }
        }
        const initializer = expr.target.length === 2 && receiverFields.get(field);
        const value = initializer && initializerValues.get(initializer);
        if (!value) panic.unexpected("coverage blind spot: frontend/standalone.mjs:881:21");
        return value;
      }
      const binding = lexical.get(name);
      if (binding?.record) {
        let declared = binding.record;
        let value = bindingNode(binding);
        for (const member of expr.target.slice(1)) {
          const next = typeof declared !== 'string' && declared.fields.get(member);
          if (!next) panic.unexpected("coverage blind spot: frontend/standalone.mjs:890:22");
          const read = internal('value.field', {value, name: member});
          if (next.optional) return optionalMember(value, member, next);
          value = read;
          declared = next;
        }
        return {
          type: recordFieldDomain(declared),
          record: typeof declared === 'string' || declared.scalarValue ? undefined : declared,
          node: value,
        };
      }
      panic.unexpected("[盲点暴力改写] JSB standalone:1459:remaining");
    }
    if (expr.op === 'fixed-tuple-at') {
      const tuple = lowerChild(expr.tuple);
      if (tuple.type !== 'fixed-tuple') fail('fixed tuple access requires an acquired positional tuple');
      return {type: expr.type, node: internal('value.tuple_at', {value: tuple.node, index: expr.index})};
    }
    if (expr.op === 'vector-number-at') {
      const vector = lowerChild(expr.vector), index = lowerChild(expr.index);
      if (vector.type !== 'number[]' || index.type !== 'number')
        { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1256:9"); }
      return {type: 'number', node: internal('value.vector_number_at', {vector: vector.node, index: index.node})};
    }
    if (expr.op === 'same-number') {
      const left = lowerChild(expr.left), right = lowerChild(expr.right);
      if (left.type !== 'number' || right.type !== 'number') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1261:62"); }
      // One already acquired lexical value necessarily agrees with itself,
      // even for signed zero. Do not compare erased numeric expressions here.
      if (left.node.op === 'var' && right.node.op === 'var' && left.node.name === right.node.name)
        return {type: 'bool', node: internal('const', {type: 'bool', value: true})};
      const binding = node => {
        if (node.op === 'var') {
          for (const candidate of lexical.values()) if (candidate.name === node.name) return candidate;
        }
      };
      const sameAcquiredSlot = (read, item) => {
        const slot = binding(item)?.vectorSlot;
        return slot && read.op === 'value.vector_number_at'
          && read.vector.op === 'var' && read.index.op === 'var' && read.index.name === slot.index
          && (read.vector.name === slot.vector || binding(read.vector)?.vectorPrefix === slot.vector);
      };
      if (!sameAcquiredSlot(left.node, right.node) && !sameAcquiredSlot(right.node, left.node)) {
        fail('N.sameNumber requires proved identity of an acquired number; comparison of distinct operands is not yet supported');
      }
      return {type: 'bool', node: internal('value.same_number', {left: left.node, right: right.node})};
    }
    if (expr.op === 'vector-every') {
      const vector = lowerChild(expr.vector);
      if (vector.type !== 'number[]') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1266:39"); }
      const callback = new Map(lexical);
      const item = acquisitionName(), index = acquisitionName();
      if (expr.item !== undefined) callback.set(expr.item, {type: 'number', name: item,
        ...(vector.node.op === 'var' && inputVectors.has(vector.node.name)
          && {vectorSlot: {vector: vector.node.name, index}})});
      if (expr.index !== undefined) callback.set(expr.index, {type: 'number', name: index});
      const predicate = emitOperand(expr.predicate, callback, entryScope);
      if (predicate.type !== 'bool') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1272:38"); }
      return {type: 'bool', node: internal('value.vector_every', {vector: vector.node,
        item, index, predicate: predicate.node})};
    }
    if (expr.op === 'vector-spread') {
      const parts = expr.parts.map(part => {
        const value = lowerChild(part.value);
        if (part.spread && value.type === 'number[]') return value.node;
        if (!part.spread && value.type === 'number')
          return internal('value.number_vector', {items: [value.node]});
        panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1282:9");
      });
      return {type: 'number[]', node: internal('value.vector_concat', {parts})};
    }
    if (expr.op === 'array') {
      if (expr.items.some(item => item.op === 'opaque')) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1287:58"); }
      const items = expr.items.map(lowerChild);
      const values = items.map(item => item.node);
      if (!expr.fixed && items.every(item => item.type === 'number'))
        return {type: 'number[]', node: internal('value.number_vector', {items: values})};
      return {type: 'fixed-tuple', node: internal('value.fixed_tuple', {items: values})};
    }
    if (expr.op === 'select') {
      const test = lowerChild(expr.condition);
      let yesScope = lexical, noScope = lexical;
      const condition = expr.condition;
      if (condition.op === 'binary' && ['===', '!=='].includes(condition.operator)) {
        const isNull = node => node.op === 'literal' && node.type === 'null';
        const other = isNull(condition.left) ? condition.right : isNull(condition.right) ? condition.left : undefined;
        const binding = other?.op === 'var' && lexical.get(other.name);
        if (binding?.type === 'text?') {
          const nonnull = new Map(lexical);
          // Only the same already-bound value narrows on the proved arm;
          // its node, name and public nullable input contract are unchanged.
          nonnull.set(other.name, {...binding, type: 'text'});
          if (condition.operator === '!==') yesScope = nonnull;
          else noScope = nonnull;
        }
      }
      const yes = emitOperand(expr.whenTrue, yesScope, entryScope), no = emitOperand(expr.whenFalse, noScope, entryScope);
      if (test.type === 'bool' && (yes.type === 'unknown' || no.type === 'unknown')) {
        return {type: 'unknown', node: internal('if', {cond: test.node,
          then: asUnknownScalar(yes), else: asUnknownScalar(no)})};
      }
      const isNull = operand => operand.op === 'literal' && operand.type === 'null';
      const numeric = type => type === 'number' || type === 'number?';
      if (test.type === 'bool' && yes.type !== no.type
          && (numeric(yes.type) && (numeric(no.type) || isNull(expr.whenFalse))
              || numeric(no.type) && isNull(expr.whenTrue))) {
        return {type: 'number?', node: internal('if', {cond: test.node,
          then: asNullableNumber(yes), else: asNullableNumber(no)})};
      }
      if (test.type === 'bool' && (yes.type === 'data-record' && isNull(expr.whenFalse)
          || no.type === 'data-record' && isNull(expr.whenTrue))) {
        const absent = internal('const', {type: 'ref?', value: null});
        return {type: 'data-record?', node: internal('if', {cond: test.node,
          then: isNull(expr.whenTrue) ? absent : yes.node, else: isNull(expr.whenFalse) ? absent : no.node})};
      }
      // A missing alternative is part of the checked scalar range, not a
      // wide primitive choice. Keep the tagged union for later narrowing.
      if (test.type === 'bool' && yes.type !== no.type) {
        const types = [yes.type, no.type];
        const scalar = ['number', 'bool', 'text'].find(base => {
          const optional = base + ' | undefined';
          return types.every(type => type === base || type === 'undefined' || type === optional);
        });
        if (scalar) {
          const type = scalar + ' | undefined';
          const returns = 'union<' + wire(scalar) + '|undefined>';
          const widen = arm => arm.type === type ? arm.node
            : internal('widen_union', {value: arm.node, returns});
          return {type, node: internal('if', {cond: test.node, then: widen(yes), else: widen(no)})};
        }
      }
      const joined = yes.type === no.type ? yes.type
        : [yes.type, no.type].every(isTextDomain) ? 'text?' : undefined;
      if (test.type === 'bool' && !joined && canComparePrimitive(yes) && canComparePrimitive(no)) {
        return {type: 'primitive-choice', node: internal('if', {
          cond: test.node, then: asPrimitiveChoice(yes), else: asPrimitiveChoice(no),
        })};
      }
      if (test.type !== 'bool' || !joined) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1333:44"); }
      return {type: joined, record: yes.record,
        node: internal('if', {cond: test.node, then: yes.node, else: no.node})};
    }
    panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1337:5");
  }
  function returnValue(node, scope, target) {
    if (target.returns === 'callable?') return lowerNullableCallable(node, scope, target.ast);
    if (target.orderedMap) return internal('value.ordered_text_map', {entries: mapEntries(node, scope, mapEntryArrays, bindings)});
    const value = emitOperand(lowerExpression(node, target.ast, lowerCall), scope, target.entryScope);
    if (target.returns === 'number?') return asNullableNumber(value);
    if (target.returns === 'unknown') return asUnknownScalar(value);
    if (value.type !== target.returns && !(isTextDomain(value.type) && isTextDomain(target.returns)))
      panic.unexpected("coverage blind spot: frontend/standalone.mjs:943:7");
    return value.node;
  }

  // Functions remain separate IR frames. Their return and abrupt completion
  // are interpreted by the engine only when a reached call acquires them.
  function lowerHelperBody(declaration, ast, scope, returns, patterns, entryScope = false) {
    const target = {ast, returns, entryScope};
    if (!ts.isBlock(declaration.body)) return returnValue(declaration.body, scope, target);
    const base = terminatingTailBase(declaration, ast);
    if (base) return returnValue(base, scope, target);
    const [first, ...remaining] = declaration.body.statements;
    const terminal = first && !remaining.length && ts.isReturnStatement(first) && first.expression;
    if (terminal && !patterns.length) return returnValue(terminal, scope, target);
    const expressionFor = expression => panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1359:41");
    const steps = [];
    for (const {pattern, name} of patterns) bindRecordPattern(pattern, variable(name), scope, steps, expressionFor);
    return internal('action', {returns: wire(returns),
      steps: steps.concat(statements(declaration.body.statements, scope, target))});
  }

  function terminatingTailBase(declaration, ast) {
    if (!ts.isFunctionDeclaration(declaration) || !declaration.name
        || declaration.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.AsyncKeyword)) return;
    const formals = declaration.parameters;
    if (formals.some(param => !ts.isIdentifier(param.name) || param.dotDotDotToken || param.questionToken)) return;

    const [first, second] = declaration.body.statements;
    const returned = statement => {
      if (statement && ts.isBlock(statement)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1374:47"); }
      return statement && ts.isReturnStatement(statement) && statement.expression
        ? unwrap(statement.expression) : undefined;
    };
    let condition, yes, no;
    const terminal = !second && returned(first);
    if (terminal && ts.isConditionalExpression(terminal)) {
      ({condition, whenTrue: yes, whenFalse: no} = terminal);
      yes = unwrap(yes);
      no = unwrap(no);
    } else if (first && ts.isIfStatement(first) && declaration.body.statements.length <= 2) {
      if (second && first.elseStatement) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1388:42"); }
      ({expression: condition, thenStatement: yes, elseStatement: no} = first);
      yes = returned(yes);
      no = returned(no ?? second);
    }
    if (!yes || !no) return;

    const isSelfCall = node => ts.isCallExpression(node) && ts.isIdentifier(unwrap(node.expression))
      && bindings.getSymbolAtLocation(unwrap(node.expression))?.valueDeclaration === declaration;
    if (isSelfCall(yes) === isSelfCall(no)) return;
    const baseOnTrue = isSelfCall(no);
    const base = baseOnTrue ? yes : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1399:37");
    const tail = baseOnTrue ? no : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1400:36");
    if (tail.arguments.length !== formals.length) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1401:51"); }

    const refersTo = (node, binding) => ts.isIdentifier(unwrap(node))
      && bindings.getSymbolAtLocation(unwrap(node))?.valueDeclaration === binding;
    const changed = formals.map((formal, index) => ({formal, argument: unwrap(tail.arguments[index])}))
      .filter(({formal, argument}) => !refersTo(argument, formal));
    if (changed.length !== 1) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1407:31"); }
    const [{formal: rank, argument: step}] = changed;
    if (scalarAt(rank.name) !== 'number' || !ts.isBinaryExpression(step) || !refersTo(step.left, rank)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1409:105"); }
    const test = unwrap(condition);
    if (!ts.isBinaryExpression(test)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1411:39"); }
    const rankOnLeft = refersTo(test.left, rank);
    if (rankOnLeft === refersTo(test.right, rank)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1413:52"); }

    const numericLiteral = expression => {
      const value = lowerExpression(expression, ast);
      return value.op === 'literal' && value.type === 'number' ? value : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1417:74");
    };
    const limit = rankOnLeft ? test.right : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1419:45");
    numericLiteral(limit);
    const relation = test.operatorToken.kind;
    const below = relation === ts.SyntaxKind.LessThanToken || relation === ts.SyntaxKind.LessThanEqualsToken;
    const above = relation === ts.SyntaxKind.GreaterThanToken || relation === ts.SyntaxKind.GreaterThanEqualsToken;
    if (!below && !above) return;
    const belowWhenTrue = rankOnLeft ? below : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1426:48");
    const decreasing = baseOnTrue ? belowWhenTrue : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1427:53");
    const requiredStep = decreasing ? ts.SyntaxKind.MinusToken : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1428:66");
    const delta = numericLiteral(step.right);
    if (step.operatorToken.kind !== requiredStep || !delta
        || (delta.decimal ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1431:29") : BigInt(delta.value) <= 0n)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1431:82"); }

    const readsRank = node => refersTo(node, rank) || ts.forEachChild(node, readsRank);
    // Each tail call changes only the finite numeric rank, by a fixed
    // positive distance toward the base interval. The base expression
    // sees the same remaining arguments and is reached exactly once.
    return readsRank(base) ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1437:30") : base;
  }

  function bindRecordPattern(pattern, acquired, scope, steps, expressionFor) {
    const excluded = [];
    for (const member of pattern.elements) {
      if (!ts.isIdentifier(member.name)
          || member.propertyName && !(ts.isIdentifier(member.propertyName) || ts.isStringLiteral(member.propertyName)))
        { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1445:9"); }
      const localName = acquisitionName();
      if (member.dotDotDotToken) {
        const value = internal('value.data_record', {
          parts: [{kind: 'spread', value: acquired, except: excluded}],
        });
        steps.push({op: 'let', name: localName, value});
        scope.set(member.name.text, {name: localName, type: 'data-record'});
        continue;
      }
      const checked = bindings.getTypeAtLocation(member.name);
      let type = scalarType(checked);
      if (!type && (bindings.isTupleType(checked) || bindings.isArrayType(checked))) type = 'fixed-tuple';
      if (!type) panic.unexpected("coverage blind spot: frontend/standalone.mjs:981:26");
      const field = (member.propertyName ?? member.name).text;
      excluded.push(field);
      const value = member.initializer
        ? internal('value.field_with_default', {
          value: acquired, name: field, fallback: expressionFor(member.initializer).node,
        })
        : internal('value.field', {value: acquired, name: field});
      steps.push({op: 'let', name: localName, value});
      scope.set(member.name.text, {name: localName, type});
    }
  }

  function localClassAtConstruction(source, ast) {
    if (!ts.isNewExpression(source) || source.arguments?.length || !ts.isIdentifier(source.expression)) return;
    const declaration = bindings.getSymbolAtLocation(source.expression)?.valueDeclaration;
    if (declaration?.parent !== ast || !inertSourceClass(declaration) || ((declaration.modifiers) == null ? undefined : panic.unexpected("coverage blind spot: d299060b0:tools/frontend/standalone.mjs:1461:95"))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1474:105"); }
    return declaration;
  }

  function localClassFields(declaration, role) {
    const name = declaration.name.text;
    if (!admissibleRecordName(name)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1480:38"); }
    if (active.has(declaration)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1481:34"); }
    consumeHelperCall('class initialization', file + '#' + name, active.size >= 128);
    const fields = new Map();
    const values = new Map();
    // Instance initializers run at construction with module lexical bindings.
    const moduleScope = new Map();
    const ast = declaration.getSourceFile();
    active.add(declaration);
    try {
      for (const member of declaration.members) {
        const field = member.name.text;
        const type = bindings.getBaseTypeOfLiteralType(bindings.getTypeAtLocation(member.name));
        const domain = resolvedParameter(type, bindings);
        if (!scalar(domain) || !member.initializer || fields.has(field))
          { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1495:11"); }
        const value = emitOperand(lowerExpression(member.initializer, ast, lowerCall), moduleScope, false);
        if (value.type !== scalar(domain)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1497:44"); }
        fields.set(field, domain);
        values.set(field, value.node);
      }
    } finally {
      active.delete(declaration);
    }
    return {name, fields, values};
  }

  function localThrownRecord(expression, ast) {
    const declaration = localClassAtConstruction(unwrap(expression), ast);
    if (!declaration) return;
    const {name, fields, values} = localClassFields(declaration, 'local exception');
    const wire = 'record<' + Array.from(fields, ([field, domain]) => field + ':' + recordFieldWire(domain)).sort().join(',') + '>';
    bindRecord({name, declaration, fields, wire});
    exceptions.set(name, name);
    return {op: 'throw', class: name, payload: {
      op: 'construct_record', nominal: name,
      arguments: [...values.values()], field_arguments: [...values.keys()].map((field, index) => [field, index]),
    }};
  }

  function unitDecimalWhile(statement, scope, expressionFor) {
    const {expression, statement: body} = statement;
    const test = unwrap(expression);
    const step = ts.isBlock(body) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1523:38") ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1523:69") : body;
    if (!ts.isBinaryExpression(test) || !ts.isExpressionStatement(step)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1524:74"); }
    const update = unwrap(step.expression);
    if (!ts.isPrefixUnaryExpression(update) && !ts.isPostfixUnaryExpression(update)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1526:86"); }
    const counter = unwrap(update.operand);
    if (!ts.isIdentifier(counter)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1528:36"); }
    const binding = scope.get(counter.text);
    if (binding?.type !== 'number') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1530:37"); }
    const symbol = bindings.getSymbolAtLocation(counter);
    const [left, right] = [unwrap(test.left), unwrap(test.right)];
    const direct = ts.isIdentifier(left) && bindings.getSymbolAtLocation(left) === symbol;
    const reverse = ts.isIdentifier(right) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1534:47");
    if (direct === reverse) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1535:29"); }
    const comparison = {
      [ts.SyntaxKind.LessThanToken]: ['Lt', 'Gt'],
      [ts.SyntaxKind.LessThanEqualsToken]: ['Le', 'Ge'],
      [ts.SyntaxKind.GreaterThanToken]: ['Gt', 'Lt'],
      [ts.SyntaxKind.GreaterThanEqualsToken]: ['Ge', 'Le'],
    }[test.operatorToken.kind];
    const operator = comparison?.[direct ? 0 : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1542:48")];
    const incrementing = operator === 'Lt' || panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1543:47");
    const decrementing = operator === 'Gt' || operator === 'Ge';
    if (!(incrementing && update.operator === ts.SyntaxKind.PlusPlusToken)
        && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1546:12")) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1546:82"); }
    const bound = expressionFor(direct ? right : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1547:50"));
    const literal = bound.node.op === 'widen_integer' ? bound.node.value : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1548:76");
    if (bound.type !== 'number' || literal.op !== 'const') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1549:60"); }
    return {op: 'unit_decimal_while', binding: binding.name, operator,
      limit: {type: literal.type, value: literal.value}};
  }

  function statements(source, scope, target, block) {
    const {ast, entryScope, localIr} = target;
    const expressionFor = expression => emitOperand(lowerExpression(expression, ast, lowerCall), scope, entryScope);
    const steps = [];
    const writable = new Set(block === fn.body ? names.keys() : []);
    let before = block?.getFirstToken(ast).end;
    for (let index = 0; index <= source.length; index++) {
      const statement = source[index];
      if (localIr && block) {
        const end = statement ? statement.getStart(ast) : block.end - 1;
        for (const {text, line} of localIr.after(before, end)) {
          const binding = /^([A-Za-z_$][\w$]*)\s*(?:\+=|=(?!=))/.exec(text)?.[1];
          if (!writable.has(binding) || scope.get(binding)?.type !== 'number')
            { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1567:13"); }
          const slots = Object.fromEntries(Array.from(scope, ([source, slot]) => [source, slot.name]));
          steps.push({op: 'local_ir', source: {text, location: `${file}:${line}`, range_slots: slots,
            ...(hasLocalDirectiveNamespace(bindings, statement ?? panic.unexpected("[盲点暴力改写] JSB standalone:1801:64:1801:72")) && panic.unexpected("[盲点暴力改写] JSB standalone:1801:74:1801:95"))}});
        }
      }
      if (!statement) break;
      before = statement.end;
      if (ts.isVariableStatement(statement)) {
        const kind = statement.declarationList.flags & ts.NodeFlags.BlockScoped;
        const directVar = kind === 0 && entryScope && source === fn.body.statements
          && statement.declarationList.declarations.every(local => ts.isIdentifier(local.name)
            && local.initializer && !scope.has(local.name.text));
        if (kind !== ts.NodeFlags.Const && kind !== ts.NodeFlags.Let && !directVar)
          { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1580:11"); }
        for (const local of statement.declarationList.declarations) {
          if (target.orderedMap && kind === ts.NodeFlags.Const && ts.isIdentifier(local.name) && local.initializer
              && ts.isArrayLiteralExpression(unwrap(local.initializer))
              && local.type && ts.isArrayTypeNode(local.type) && ts.isTupleTypeNode(local.type.elementType)) {
            const entries = orderedMapRows(unwrap(local.initializer), scope, mapEntryArrays, bindings);
            mapEntryArrays.set(bindings.getSymbolAtLocation(local.name), entries);
            continue;
          }
          if (ts.isIdentifier(local.name) && !local.initializer && unreferencedName(local.name, ast)) continue;
          if (ts.isArrayBindingPattern(local.name) && local.initializer) {
            const literal = unwrap(local.initializer);
            const bindingElements = local.name.elements;
            if (ts.isArrayLiteralExpression(literal) && bindingElements.length <= literal.elements.length
                && bindingElements.every(item => ts.isBindingElement(item) && ts.isIdentifier(item.name)
                  && !item.dotDotDotToken && !item.initializer)
                && literal.elements.every(item => !ts.isOmittedExpression(item) && !ts.isSpreadElement(item))) {
              // Acquire the complete literal before introducing any of the binding names.
              const slots = literal.elements.map(item => {
                const { type, node } = expressionFor(item);
                const name = acquisitionName();
                steps.push({op: 'let', name, value: node});
                return {name, type};
              });
              bindingElements.forEach((item, index) => scope.set(item.name.text, slots[index]));
              continue;
            }
          }
          if (ts.isObjectBindingPattern(local.name) && local.initializer) {
            const captured = expressionFor(local.initializer);
            const name = acquisitionName();
            steps.push({op: 'let', name, value: captured.node});
            bindRecordPattern(local.name, variable(name), scope, steps, expressionFor);
            continue;
          }
          if (ts.isIdentifier(local.name) && local.initializer && ts.isArrowFunction(unwrap(local.initializer))) {
            const arrow = unwrap(local.initializer);
            if (arrow.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.AsyncKeyword)
                && unreferencedName(local.name, ast)) continue;
            const {returned, node} = lowerClosedCallable(arrow, scope, ast, entryScope);
            const name = acquisitionName();
            steps.push({op: 'let', name, value: node});
            scope.set(local.name.text, {name, type: 'local-closure', closureReturn: returned});
            continue;
          }
          if (!ts.isIdentifier(local.name) || !local.initializer)
            { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1626:13"); }
          const initializer = lowerExpression(local.initializer, ast, lowerCall);
          const unobservedAsync = initializer.op === 'source-call' && !initializer.awaited
            && initializer.declaration.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword)
            && unreferencedName(local.name, ast);
          const value = emitOperand(initializer, scope, entryScope, unobservedAsync);
          if (unobservedAsync) {
            const {function: target, arguments: operands, defaults} = value.node;
            if (defaults.length || operands.some(arg => arg.kind !== 'value'))
              { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1635:15"); }
            const args = operands.map(({value}) => {
              const name = acquisitionName();
              steps.push({op: 'let', name, value});
              return name;
            });
            steps.push({op: 'invoke_detached', function: target, args});
            continue;
          }
          if (value.type === 'opaque-callable') unavailableReceivers.add(bindings.getSymbolAtLocation(local.name));
          const name = acquisitionName();
          steps.push({op: 'let', name, value: value.node});
          // The first segment of this immutable concatenation is the
          // already acquired input vector; indexing its prefix preserves identity.
          const prefix = kind === ts.NodeFlags.Const && value.node.op === 'value.vector_concat'
            && value.node.parts[0];
          scope.set(local.name.text, {name, type: value.type, record: value.record,
            ...(prefix?.op === 'var' && inputVectors.has(prefix.name) && {vectorPrefix: prefix.name})});
          if (kind !== ts.NodeFlags.Const) writable.add(local.name.text);
        }
      } else if (ts.isReturnStatement(statement) && statement.expression) {
        steps.push({op: 'return', value: returnValue(statement.expression, scope, target)});
      } else if (ts.isThrowStatement(statement)) {
        const literal = directThrowLiteral(statement.expression, bindings, ast);
        if (literal) {
          steps.push({op: 'throw_value', value: literal});
          continue;
        }
        const operand = unwrap(statement.expression);
        if (ts.isIdentifier(operand) && scope.has(operand.text)) {
          const checked = scalarAt(operand);
          const binding = scope.get(operand.text);
          if (['number', 'bool', 'text'].includes(checked) && binding.type === checked) {
            steps.push({op: 'throw_value', value: expressionFor(operand).node});
            continue;
          }
        }
        const record = localThrownRecord(statement.expression, ast);
        if (record) {
          steps.push(record);
          continue;
        }
        const thrown = nativeTextErrorConstructor(statement.expression, bindings);
        if (!thrown) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1663:22"); }
        const payload = expressionFor(thrown.message);
        if (payload.type !== 'text') panic.unexpected("coverage blind spot: frontend/standalone.mjs:1020:38");
        exceptions.set(thrown.name, 'text');
        const cause = thrown.cause ? expressionFor(thrown.cause).node : undefined;
        steps.push({op: 'throw', class: thrown.name, payload: payload.node, cause});
      } else if (ts.isExpressionStatement(statement)) {
        const value = expressionFor(statement.expression);
        steps.push({op: 'discard', value: value.node});
      } else if (ts.isWhileStatement(statement)) {
        const loop = unitDecimalWhile(statement, scope, expressionFor);
        if (!loop) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1673:20"); }
        steps.push(loop);
      } else if (ts.isIfStatement(statement)) {
        let cond = expressionFor(statement.expression);
        if (cond.type === 'number') {
          const zero = asDecimal(internal('const', {type: 'number', value: '0'}));
          cond = {type: 'bool', node: internal('exact_decimal_binary', {operator: 'Ne', left: cond.node, right: zero})};
        }
        if (cond.type !== 'bool') { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1681:35"); }
        const arm = node => {
          if (!node) return [];
          const body = ts.isBlock(node) ? node : undefined;
          return statements(body?.statements ?? [node], new Map(scope), target, body);
        };
        steps.push({op: 'branch', condition: cond.node, yes: arm(statement.thenStatement), no: arm(statement.elseStatement)});
      } else if (ts.isSwitchStatement(statement)) {
        const selector = expressionFor(statement.expression);
        if (!isRecordReference(selector) && !['number', 'bool', 'text', 'text?'].includes(selector.type))
          { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1691:11"); }
        const name = acquisitionName(), acquired = variable(name);
        steps.push({op: 'let', name, value: selector.node});
        const cases = [...statement.caseBlock.clauses].reverse();
        const bodies = new Map();
        let continuation = [];
        for (const clause of cases) {
          if (clause.statements.length) {
            if (!ts.isReturnStatement(clause.statements.at(-1))) panic.unexpected("coverage blind spot: frontend/standalone.mjs:1039:64");
            continuation = statements(clause.statements, new Map(scope), target);
          }
          bodies.set(clause, continuation);
        }
        let chain = bodies.get(cases.find(ts.isDefaultClause)) ?? [];
        for (const clause of cases.filter(ts.isCaseClause)) {
          const label = expressionFor(clause.expression);
          const reference = recordComparison({...selector, node: acquired}, label);
          const text = isTextDomain(selector.type) && isTextDomain(label.type);
          if (!reference && !text && selector.type !== label.type)
            { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1710:13"); }
          const arms = {left: acquired, right: label.node};
          const condition = reference ?? (selector.type === 'number'
            ? internal('exact_decimal_binary', {operator: 'Eq', ...arms})
            : internal(text ? 'value.text_equal' : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1714:52"), arms));
          chain = [{op: 'branch', condition, yes: bodies.get(clause), no: chain}];
        }
        steps.push(...chain);
      } else if (ts.isBlock(statement)) {
        steps.push({op: 'scope', body: statements(statement.statements, new Map(scope), target, statement)});
      } else { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1720:14"); }
    }
    return steps;
  }
  // Set each local binding in order; the incoming P slots stay unchanged.
  const initializedParameters = new Map();
  for (const formal of params) {
    let bound = names.get(formal.publicName);
    if (formal.initializer) {
      const value = emitOperand(lowerExpression(formal.initializer, sf, lowerCall), initializedParameters, true);
      if (value.type !== bound.type) panic.unexpected("[盲点暴力改写] JSB standalone:1973:38:1973:115");
      const incoming = variable(formal.name);
      const name = acquisitionName();
      startup.push({op: 'let', name, value: internal('if', {
        cond: internal('value.is_undefined', {value: incoming}),
        then: value.node,
        else: internal('narrow_defined', {value: incoming, returns: valueType(formal.domain)}),
      })});
      bound = {...bound, name};
      names.set(formal.publicName, bound);
    }
    initializedParameters.set(formal.publicName, bound);
  }
  const returns = orderedMap ? 'map<text,text>' : parameter(returnDomain);
  const entryTarget = {ast: sf, returns, orderedMap, entryScope: true, localIr: directives};
  const [first, ...remaining] = fn.body.statements;
  const steps = !directives?.hasPending() && first && !remaining.length && ts.isReturnStatement(first) && first.expression
    ? undefined : statements(fn.body.statements, new Map(names), entryTarget, fn.body);
  directives?.requireConsumed(line => panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standalone.mjs:1731:39"));
  const body = steps || startup.length
    ? {op: 'action', returns: wire(returns),
      steps: [...startup, ...(steps ?? [{op: 'return', value: returnValue(first.expression, names, entryTarget)}])]}
    : returnValue(first.expression, names, entryTarget);
  if (linked) {
    // Bound the number of serialized operations across all function bodies.
    const outstanding = [body, ...helperBodies.values()];
    let remainingNodes = 65_536;
    while (outstanding.length) {
      const next = outstanding.pop();
      if (--remainingNodes < 0) {
        panic.capacity('linked result size budget exceeded at ' + file + '#' + entry, {location: file, target: entry});
      }
      if (next !== null && typeof next === 'object') {
        for (const value of Object.values(next)) outstanding.push(value);
      }
    }
  }
  const types = Object.fromEntries(Array.from(boundRecords.values(), record => [record.name, {
    fields: Object.fromEntries(Array.from(record.fields, ([name, field]) => [name, recordFieldDomain(field)])),
    optional_fields: Array.from(record.fields, ([name, field]) => field.optional && name).filter(Boolean),
  }]));
  return projectInput(file, entry, params, returnDomain, orderedMap, returns, body, fn.getText(sf), {
    types, helperBodies, helperSources, numericWire: true,
    ...(exceptions.size && {exceptions: Object.fromEntries(exceptions)}),
  });
}

function projectInput(file, entry, params, returnDomain, orderedMap, returns, body, excerpt, typed = {}) {
  const binding = 'run';
  const moduleFile = 'Module.ts';
  const wireType = param => param.entryWire ?? (param.record ? param.record.wire
    : param.domain === nullableNumber ? 'ts_unknown_input' : valueType(param.domain));
  const run = {
    params: params.map(param => ({name: param.name, type: wireType(param)})),
    returns: returns === 'void' ? 'unit' : orderedMap ? 'map<text,text>'
      : returnDomain === nullableNumber ? 'ts_unknown_input'
      : !typed.numericWire && returnDomain === 'number' ? 'number' : valueType(returnDomain),
    origin: {path: moduleFile, excerpt},
    body,
  };
  return {binding, moduleFile, helperSources: typed.helperSources, project: {
    schema: 'normalizer.kernel-input/1', entries: [binding],
    ...(typed.ports && {ports: typed.ports}),
    ...(typed.exceptions && {exceptions: typed.exceptions}),
    entry_contexts: {[binding]: {
      function: file + '#' + entry, returns,
      ...(params.some(param => param.openReference) && {open_references: params.filter(param => param.openReference).map(param => param.name)}),
      ...(typed.externalResults && {external_results: typed.externalResults}),
      ...(typed.environment && {environment: typed.environment}),
      ...(typed.filterStateToObserved && {filter_state_to_observed: true}),
      ...(typed.types && Object.keys(typed.types).length && {types: typed.types}),
      parameters: Object.fromEntries(params.map(param => [param.publicName, {
        position: param.position, type: param.entryType ?? (param.record ? param.record.name + (param.record.nullable ? '?' : '') : parameter(param.domain)),
        ...(param.record?.inline && {inline_record: true}),
      }])),
    }},
    functions: {
      ...Object.fromEntries(typed.helperBodies ?? []),
      ...Object.fromEntries((typed.literalCallTargets ?? []).map(target => [target, run])),
      run,
    },
  }};
}

/** Parse, type-check and lower without selecting an execution transport. */
export function lowerModule(root, locator) {
  const {file, name: entry} = entryLocator(locator, fail);
  if (!file.endsWith('.ts') || file.endsWith('.d.ts')) fail('standalone entry must be an executable .ts source file');
  const resolveProjectSource = projectSources(root);
  const compilerOptions = projectTypeScriptOptions(root);
  const sourceEntry = resolveProjectSource(file);
  const {declared, name, path} = sourceEntry;
  if (!path.endsWith('.ts') || path.endsWith('.d.ts')) fail('standalone .ts entry must resolve to an executable .ts source file');
  const source = readSourceText(path, name);
  const rootReceiver = entry.includes('.');
  const linked = rootReceiver || hasProjectImports(source, declared)
    ? checkedProjectModules(sourceEntry, resolveProjectSource, fail, {rootReceiver, ...compilerOptions}) : undefined;
  const {binding, project, moduleFile, helperSources} = compile(source, name, entry, declared, linked, compilerOptions);
  return {entry: binding, project, origins: [[moduleFile, source], ...(helperSources ?? [])]};
}
