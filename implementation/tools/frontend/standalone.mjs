import { readSourceText } from './source-text.mjs';
// Standalone TypeScript source, checked and lowered without executing user code.
// It parses, never executes, the module and uses the shared PERS kernel.
import { DiagnosticFailure } from '../diagnostics/internal.mjs';
import { dirname } from 'node:path';
import ts from 'typescript';
import { closedReceiver } from './module-receiver.mjs';
import { checkedProjectModules, hasProjectImports } from './module-links.mjs';
import { definedModuleExport, isLocalExportList, lowerExpression, nativeTextErrorConstructor, staticMemberName, textWireValue, unwrapParens as unwrap } from './source-syntax.mjs';
import { eventContract } from './module-event-project.mjs';
import { compileTypedTuple } from './module-tuple.mjs';
import { compileTypedListener } from './module-listener.mjs';
import { checkedTypeScript, failTypedModule, isCompilerLibrary, typedModuleAst } from './typed-module.mjs';
import { entryLocator } from './entry-locator.mjs';
import { nativeTextFlow, unknownValueModule } from './module-unknown-text.mjs';
import { projectSources } from './project-source.mjs';
import {isOfficialNamespaceImport, standardCalls} from './standard-library.mjs';

const domains = new Map([['number', ['int', 'number']], ['boolean', ['boolean', 'bool']], ['string', ['String', 'text']]]);
const scalar = domain => domains.get(domain)?.[1];
const readonlyVector = 'ReadonlyArray<number>';
const readonlyMap = 'ReadonlyMap<string,string>';
const nullableText = 'string|null';
const isTextDomain = kind => kind === 'text' || kind === 'text?';
const isScalarDomain = kind => kind === 'number' || kind === 'bool' || isTextDomain(kind);
const parameter = domain => scalar(domain) ?? (domain === readonlyVector ? 'number[]'
  : domain === nullableText ? 'text?' : domain === 'unknown' ? 'unknown' : null);
const valueType = domain => domain === readonlyVector ? 'vector<decimal>'
  : domain === 'number' ? 'decimal'
  : domain === 'string' ? 'text?' : domain === 'unknown' ? 'ts_unknown_input' : parameter(domain);
function declaredParameter(node, checker) {
  return resolvedParameter(node && checker?.getTypeAtLocation(node), checker);
}

function resolvedParameter(type, checker) {
  // Compare the compiler's native array type, not a source identifier
  // named ReadonlyArray. A tuple or branded primitive is not a vector.
  if (type && checker.isArrayType(type) && type.target?.symbol?.name === 'ReadonlyArray') {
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
  if (type && (type.flags & ts.TypeFlags.Boolean)) return 'boolean';
}

function declaredRecord(node, checker) {
  if (!node || !checker || !ts.isTypeReferenceNode(node)) return;
  let remaining = 4096;
  const visit = (type, active) => {
    if (active.has(type)) return;
    if (--remaining < 0 || active.size > 96)
      throw new Error('[NORM-ANALYSIS-INCOMPLETE] named record shape expansion exceeds its analysis budget');
    active.add(type);
    try { return resolvedRecord(type, checker, node, nested => visit(nested, active)); }
    finally { active.delete(type); }
  };
  return visit(checker.getTypeAtLocation(node), new Set());
}

const recordFieldWire = field => typeof field === 'string' ? valueType(field) : field.wire;
const recordFieldDomain = field => typeof field === 'string' ? parameter(field) : field.name;

function resolvedRecord(type, checker, node, nestedRecord) {
  if (!(type.flags & ts.TypeFlags.Object)) return;
  const symbol = type.aliasSymbol ?? type.getSymbol();
  if (symbol?.declarations?.length !== 1) return;
  const [declaration] = symbol.declarations;
  if (declaration.getSourceFile().isDeclarationFile) return;
  const members = ts.isInterfaceDeclaration(declaration) && !declaration.heritageClauses?.length
    ? declaration.members
    : ts.isTypeAliasDeclaration(declaration) && ts.isTypeLiteralNode(declaration.type)
      ? declaration.type.members : undefined;
  const name = symbol.name;
  if (!members?.length || !/^[A-Za-z_][A-Za-z0-9_]*$/.test(name)
      || ['void','unknown','number','money','date','instant','bool','text','bytes'].includes(name)) return;
  const fields = new Map();
  for (const member of members) {
    if (!ts.isPropertySignature(member) || member.questionToken || !ts.isIdentifier(member.name)) return;
    const key = member.name.text;
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key) || fields.has(key)) return;
    const property = checker.getPropertyOfType(type, key);
    if (!property) return;
    const actual = checker.getTypeOfSymbolAtLocation(property, node);
    const domain = resolvedParameter(actual, checker);
    const field = ['number', 'boolean', 'string', nullableText].includes(domain) ? domain : nestedRecord(actual);
    if (!field) return;
    fields.set(key, field);
  }
  const wire = 'record<' + Array.from(fields, ([key, field]) => key + ':' + recordFieldWire(field)).sort().join(',') + '>';
  return {name, declaration, fields, wire};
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
    if (!ts.isIdentifier(param.name) || param.initializer || param.dotDotDotToken || param.questionToken)
      return {error: 'expected named required parameters'};
    names.add(param.name.text);
  }
  return {names};
}

function libraryDeclaration(declaration) {
  const file = declaration?.getSourceFile();
  return file?.isDeclarationFile && isCompilerLibrary(file.fileName, dirname(file.fileName));
}

// A strongly typed project interface may describe a caller-supplied callable
// without supplying its implementation. Preserve its receiver as an opaque
// input, not as an external port or a source body.
function callableInput(parameter, checker) {
  if (!checker) return false;
  const type = checker.getTypeAtLocation(parameter.name);
  if (!(type.flags & ts.TypeFlags.Object)) return false;
  const members = checker.getPropertiesOfType(type);
  let hasCall = false;
  for (const member of members) {
    const memberType = checker.getTypeOfSymbolAtLocation(member, parameter.name);
    const signatures = checker.getSignaturesOfType(memberType, ts.SignatureKind.Call);
    if (signatures.length) hasCall = true;
    else if (!resolvedParameter(memberType, checker)) return false;
  }
  return hasCall;
}

function mapEntries(node, names, fail) {
  node = unwrap(node);
  const argument = ts.isNewExpression(node) && ts.isIdentifier(node.expression)
    && node.expression.text === 'Map' && node.arguments?.length === 1 && unwrap(node.arguments[0]);
  if (!argument || !ts.isArrayLiteralExpression(argument)) {
    fail('readonly Map requires one built-in Map construction with literal entry assembly');
  }
  const textPair = node => {
    let entry = unwrap(node);
    // A const assertion preserves the concrete tuple shape. Other casts
    // are not proof of a value's shape, type or acquisition.
    if (ts.isAsExpression(entry) && entry.type.getText() === 'const') entry = unwrap(entry.expression);
    if (!ts.isArrayLiteralExpression(entry) || entry.elements.length !== 2
        || !ts.isStringLiteral(entry.elements[0])) return;
    return [textWireValue(entry.elements[0].text), unwrap(entry.elements[1])];
  };
  return argument.elements.map(row => {
    if (!ts.isSpreadElement(row)) {
      const pair = textPair(row);
      if (!pair || !ts.isStringLiteral(pair[1])) fail('readonly Map unconditional entries must contain literal text');
      const [key, text] = pair;
      return {key, source: {kind: 'literal', text: textWireValue(text.text)}};
    }
    const candidate = unwrap(row.expression);
    const conditional = candidate && ts.isConditionalExpression(candidate);
    const cond = conditional && unwrap(candidate.condition);
    const operator = cond && ts.isBinaryExpression(cond) && cond.operatorToken.kind;
    const nullFirst = operator === ts.SyntaxKind.EqualsEqualsEqualsToken;
    const empty = conditional && unwrap(nullFirst ? candidate.whenTrue : candidate.whenFalse);
    const present = conditional && unwrap(nullFirst ? candidate.whenFalse : candidate.whenTrue);
    const entry = present && ts.isArrayLiteralExpression(present) && present.elements.length === 1
      && textPair(present.elements[0]);
    if ((!nullFirst && operator !== ts.SyntaxKind.ExclamationEqualsEqualsToken)
        || !empty || !ts.isArrayLiteralExpression(empty) || empty.elements.length || !entry) {
      fail('readonly Map requires explicitly null-guarded literal text entries');
    }
    const operands = [unwrap(cond.left), unwrap(cond.right)];
    const nullIndex = operands.findIndex((operand) => operand.kind === ts.SyntaxKind.NullKeyword);
    const subject = operands[1 - nullIndex];
    const [key, value] = entry;
    const input = ts.isIdentifier(value) ? names.get(value.text) : undefined;
    if (!subject || !ts.isIdentifier(subject) || !input || value.text !== subject.text || input.type !== 'text?')
      fail('readonly Map requires each null guard to protect the inserted value');
    return {key, source: {kind: 'parameter', name: input.name}};
  });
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
    && unknownValueModule(sf, fn, allowTypeImports);
  if (simple) {
    const name = parameter.name.text;
    const params = [{publicName: name, name, position: 0, domain: 'unknown'}];
    const signature = checker.getSignatureFromDeclaration(fn);
    const returnedType = signature && checker.getReturnTypeOfSignature(signature);
    if (ts.isThrowStatement(statement) && (returnedType?.flags & ts.TypeFlags.Void)) {
      return projectInput(file, entry, params, 'void', false, 'void',
        {op: 'source.throw_unknown_input', name}, fn.getText(sf));
    }
    if (ts.isReturnStatement(statement) && (returnedType?.flags & ts.TypeFlags.Unknown)) {
      return projectInput(file, entry, params, 'unknown', false, 'unknown',
        {op: 'var', name}, fn.getText(sf));
    }
  }
  const general = nativeTextFlow(sf, fn, checker, file + '#' + entry, allowTypeImports);
  if (general) {
    return projectInput(file, entry, general.params, 'string', false, 'text',
      {op: 'action', returns: 'text?', steps: general.steps}, fn.getText(sf), {exceptions: general.exceptions});
  }
  const first = fn.body.statements[0];
  if (!first || !ts.isIfStatement(first))
    fail('returning text from an unknown input requires a native type decision');
  fail('native text flow requires strict native comparisons and a proved text result on every normal path');
}

function compile(source, file, entry, physicalPath, linked) {
  if (entry.includes('.')) {
    if (!linked) throw new Error('invariant: object receiver requires the admitted TypeScript project graph');
    const {ast: sf} = linked;
    const {fn, fields, assembly} = closedReceiver(sf, entry, fail, {linked: true});
    const formals = namedParameters(fn.parameters);
    if (formals.error) fail(formals.error);
    return lowerScalarBody(sf, fn, file, entry, formals.names, {receiverFields: fields, receiverAssembly: assembly, linked});
  }
  if (linked) {
    const sf = linked.ast;
    const fn = definedModuleExport(sf, entry, fail);
    const formals = namedParameters(fn.parameters);
    if (formals.error) fail(formals.error);
    return compileUnknownValue(sf, fn, file, entry, linked.checker, true)
      ?? lowerScalarBody(sf, fn, file, entry, formals.names, {linked});
  }
  const {sf, fn} = typedModuleAst(source, physicalPath, entry);
  const formals = namedParameters(fn.parameters);
  if (formals.error) fail(formals.error);
  const isListener = fn.type?.kind === ts.SyntaxKind.VoidKeyword;
  const isStateEvent = isListener && fn.body.statements.some(st => ts.isExpressionStatement(st)
    && ts.isBinaryExpression(st.expression)
    && [ts.SyntaxKind.EqualsToken, ts.SyntaxKind.PlusEqualsToken, ts.SyntaxKind.BarBarEqualsToken,
      ts.SyntaxKind.QuestionQuestionEqualsToken].includes(st.expression.operatorToken.kind)
    && staticMemberName(st.expression.left) !== undefined);
  if (isStateEvent) {
    const project = eventContract(file, source, entry, physicalPath, {synchronous: true, parsed: sf});
    return {binding: project.entries[0], project, moduleFile: 'Prepared.ts'};
  }
  const usesStandard = sf.statements.some(isOfficialNamespaceImport);
  const checker = checkedTypeScript(physicalPath, sf, fail, {allowOfficial: usesStandard});
  const unknown = compileUnknownValue(sf, fn, file, entry, checker);
  if (unknown) return unknown;
  const first = fn.body.statements[0];
  // An unrelated type-only declaration does not select the tuple adapter.
  const isTuple = first && ts.isVariableStatement(first)
    && first.declarationList.declarations.some(decl => ts.isArrayBindingPattern(decl.name))
    && sf.statements.some(node => ts.isTypeAliasDeclaration(node) && ts.isTupleTypeNode(node.type));
  if (isListener || isTuple) {
    if (usesStandard) fail('typed listener and tuple modules do not use the official text namespace');
    if (fn.parameters.some(p => p.type?.kind !== ts.SyntaxKind.BooleanKeyword)) {
      fail('this typed statement adapter requires explicit Boolean entry parameters');
    }
    const shape = isListener ? compileTypedListener(checker, sf, fn, file)
      : compileTypedTuple(checker, sf, fn);
    const params = shape.params.map((name, position) => ({publicName: name, name, position, domain: 'boolean'}));
    const returns = isListener ? 'void' : 'number';
    return projectInput(file, entry, params, returns, false, returns, shape.result, shape.excerpt, shape);
  }
  return lowerScalarBody(sf, fn, file, entry, formals.names, {typeChecker: checker, officialChecker: usesStandard ? checker : undefined});
}

function inertSourceClass(node) {
  return ts.isClassDeclaration(node) && node.name && !node.heritageClauses?.length
    && !node.modifiers?.length && node.members.every(member =>
      ts.isPropertyDeclaration(member) && ts.isIdentifier(member.name)
      && !member.modifiers?.length && (!member.initializer || ts.isLiteralExpression(member.initializer)));
}

function lowerScalarBody(sf, fn, file, entry, formals, {receiverFields, receiverAssembly = [], linked, typeChecker, officialChecker} = {}) {
  // Nonstandard imports, top-level initialization and other module state
  // require a separate certified linked graph or receiver assembly.
  if (!receiverFields && !linked && sf.statements.some(node => !ts.isFunctionDeclaration(node) &&
      !ts.isTypeAliasDeclaration(node) && !ts.isInterfaceDeclaration(node) && !isOfficialNamespaceImport(node)
      && !isLocalExportList(node) && !inertSourceClass(node))) {
    fail('standalone scalar modules require closed function declarations');
  }
  if (fn.asteriskToken) fail('generator entry requires a closed completion contract: ' + entry);
  const bindings = linked?.checker ?? typeChecker;
  const asynchronous = fn.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword);
  const declaredReturn = fn.type;
  const returnType = declaredReturn && bindings?.getTypeAtLocation(declaredReturn);
  const orderedMap = !asynchronous && declaredOrderedMap(declaredReturn, bindings);
  const returnDomain = orderedMap ? readonlyMap : resolvedParameter(
    asynchronous && returnType ? bindings.getAwaitedType(returnType) : returnType, bindings);
  if (!orderedMap && (!parameter(returnDomain) || returnDomain === 'unknown')) fail('expected declared business scalar or non-null readonly Vector return type');
  if (orderedMap && sf.statements.some(declaration => declaration.name?.text === 'Map')) {
    fail('readonly Map requires an unshadowed built-in Map');
  }
  const names = new Map();
  const boundRecords = new Map();
  const bindRecord = record => {
    const existing = boundRecords.get(record.name);
    if (existing) {
      const sameFields = existing.wire === record.wire
        && Array.from(record.fields).every(([name, field]) =>
          recordFieldDomain(existing.fields.get(name)) === recordFieldDomain(field));
      if (existing.declaration !== record.declaration || !sameFields)
        fail('same public record name resolves to different declarations or field domains: ' + record.name);
    } else boundRecords.set(record.name, record);
    for (const field of record.fields.values()) {
      if (typeof field !== 'string') bindRecord(field);
    }
  };
  const unavailableReceivers = new Map();
  const params = fn.parameters.map((param, position) => {
    if (formals.has(param.name.text) && callableInput(param, bindings)) {
      const name = param.name.text;
      unavailableReceivers.set(bindings.getSymbolAtLocation(param.name), name);
      names.set(name, {name, type: 'opaque-callable'});
      return {publicName: name, name, domain: 'unknown', position, openReference: true};
    }
    const domain = declaredParameter(param.type, bindings);
    const record = parameter(domain) ? undefined : declaredRecord(param.type, bindings);
    if ((!parameter(domain) || domain === 'unknown') && !record)
      fail('expected declared business scalar or non-null readonly Vector for ' + param.name.text);
    if (orderedMap && param.name.text === 'Map') fail('readonly Map requires an unshadowed built-in Map');
    const binding = param.name.text;
    if (!/^[A-Za-z_$][A-Za-z0-9_$]*$/.test(binding)) fail('unsupported business parameter name ' + binding);
    if (record) bindRecord(record);
    names.set(param.name.text, {name: binding, type: record ? record.name : parameter(domain), record});
    return {publicName: param.name.text, name: binding, domain, position, record};
  });
  const active = new Set([fn]);
  let linkedCallBudget = 8_192;
  const checker = officialChecker ?? (linked?.hasOfficial ? linked.checker : undefined);
  const lowerOfficial = checker && standardCalls(checker, fail);
  // Effect classification guards the existing closed initializer subset.
  // It never evaluates an argument or a function body.
  const helpers = new Map(), helperBodies = new Map(), helperSources = new Map();
  const exceptions = {};
  const acquired = new WeakMap();
  function requiresAcquisition(node) {
    if (node === null || typeof node !== 'object') return false;
    if (acquired.has(node)) return acquired.get(node);
    const needed = node.op === 'source.unavailable_call' || node.op === 'source.clock'
      || node.op === 'throw'
      || (node.op === 'invoke' || node.op === 'invoke_arguments')
        && requiresAcquisition(helperBodies.get(node.function)?.body)
      || Object.values(node).some(requiresAcquisition);
    acquired.set(node, needed);
    return needed;
  }
  function scalarAt(node) {
    return scalarType(bindings?.getTypeAtLocation(node));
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
          && !(field.flags & ts.SymbolFlags.Optional) && field.declarations.every(plainField)))) {
      return 'data-record';
    }
  }
  function scalarType(type) {
    if (!type) return;
    if (type.flags & ts.TypeFlags.NumberLike) return 'number';
    if (type.flags & ts.TypeFlags.BooleanLike) return 'bool';
    if (type.flags & ts.TypeFlags.StringLike) return 'text';
    return parameter(resolvedParameter(type, bindings));
  }
  const wire = type => type === 'text' || type === 'text?' ? 'text?'
    : type === 'callable?' ? 'ref?' : type === 'number' ? 'decimal'
    : type === 'number[]' ? 'vector<decimal>' : type;
  const asDecimal = value => internal('widen_integer', {value});
  function helperResult(declaration) {
    const type = scalarAt(declaration.type);
    if (type) return type;
    const checked = declaration.type && bindings?.getTypeAtLocation(declaration.type);
    // A closed helper may expose unknown while all returning paths have a
    // single scalar domain. The call and its body still execute in the kernel.
    if ((checked?.flags & ts.TypeFlags.Unknown) && declaration.body
        && !(declaration.flags & ts.NodeFlags.HasImplicitReturn)) {
      const domains = new Set();
      const visit = node => {
        if (ts.isReturnStatement(node)) {
          const type = node.expression && bindings.getTypeAtLocation(node.expression);
          for (const part of type?.isUnion() ? type.types : [type]) {
            domains.add(part?.flags & ts.TypeFlags.Null ? 'text?' : scalarType(part));
          }
        } else if (!ts.isFunctionLike(node)) ts.forEachChild(node, visit);
      };
      visit(declaration.body);
      if (domains.has('text?') && [...domains].every(isTextDomain)) return 'text?';
      if (domains.size === 1) {
        const [domain] = domains;
        if (['number', 'bool', 'text'].includes(domain)) return domain;
      }
    }
    if (checked?.isUnion() && checked.types.some(t => t.flags & ts.TypeFlags.Null)
        && checked.types.filter(t => !(t.flags & ts.TypeFlags.Null))
          .every(t => bindings.getSignaturesOfType(t, ts.SignatureKind.Call).length === 1)) return 'callable?';
  }
  const acquisitionName = () => `<bound:${localSequence++}>`;
  const variable = name => internal('var', {name});
  const slot = op => internal('const', {type: 'text?', value: textWireValue(op)});
  const concatText = (left, right, displaysNull = false) =>
    internal(displaysNull ? 'text_concat_displaying_null' : 'value.text_concat', {left, right});
  const asConcatOperand = ({type, node}) => {
    if (isTextDomain(type)) return node;
    if (type === 'bool') return internal('if', {cond: node, then: slot('true'), else: slot('false')});
    return undefined;
  };
  let deferredAwait = false;
  const lowerCall = (node, lower) => {
    if (ts.isTemplateExpression(node)) return {op: 'text-template', head: node.head.text,
      spans: node.templateSpans.map(({expression, literal}) => ({value: lower(expression), tail: literal.text}))};
    if (ts.isSatisfiesExpression(node) || ts.isAsExpression(node) && node.type.getText() === 'const')
      return lower(node.expression);
    if (ts.isIdentifier(node) && node.text === 'undefined'
        && !bindings?.getSymbolAtLocation(node)?.declarations?.some(decl => !decl.getSourceFile().isDeclarationFile))
      return {op: 'undefined'};
    if (ts.isObjectLiteralExpression(node)) {
      return {op: 'make-record', parts: node.properties.map(prop => {
        if (ts.isSpreadAssignment(prop)) return {kind: 'spread', value: lower(prop.expression)};
        if (!ts.isPropertyAssignment(prop) ||
            !(ts.isIdentifier(prop.name) || ts.isStringLiteral(prop.name)) || prop.name.text === '__proto__')
          fail('local record needs plain source fields');
        return {kind: 'field', name: prop.name.text, value: lower(prop.initializer)};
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
    if (ts.isPropertyAccessExpression(node) && !node.questionDotToken
        && unwrap(node.expression).kind !== ts.SyntaxKind.ThisKeyword) {
      const type = fieldDomain(node, node.name.text);
      if (type) return {op: 'typed-field', record: lower(node.expression),
        key: {op: 'literal', type: 'string', value: textWireValue(node.name.text)}, type, name: node.name.text};
    }
    if (ts.isElementAccessExpression(node) && !node.questionDotToken
        && unwrap(node.expression).kind !== ts.SyntaxKind.ThisKeyword) {
      const type = fieldDomain(node, staticMemberName(node));
      if (type) return {op: 'typed-field', record: lower(node.expression), key: lower(node.argumentExpression), type};
    }
    if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken) {
      const optional = unwrap(node.left);
      if (ts.isCallExpression(optional) && optional.questionDotToken && scalarAt(node)) {
        const callee = bindings.getNonNullableType(bindings.getTypeAtLocation(optional.expression));
        const [signature, ...others] = bindings.getSignaturesOfType(callee, ts.SignatureKind.Call);
        if (!signature || others.length || !['number', 'bool', 'text'].includes(scalarType(bindings.getReturnTypeOfSignature(signature))))
          fail('optional invocation fallback needs a non-null scalar result on its callable arm');
        return {op: 'optional-call-fallback', callee: lower(optional.expression),
          args: optional.arguments.map(a => ts.isSpreadElement(a)
            ? {kind: 'spread', value: lower(a.expression)} : {kind: 'value', value: lower(a)}),
          otherwise: lower(node.right), type: scalarAt(node)};
      }
      const member = unwrap(node.left);
      if (ts.isPropertyAccessExpression(member) && member.questionDotToken && scalarAt(node)) {
        const owner = bindings.getNonNullableType(bindings.getTypeAtLocation(member.expression));
        const field = bindings.getPropertyOfType(owner, member.name.text);
        if (!field || field.flags & ts.SymbolFlags.Optional
          || !['number', 'bool', 'text'].includes(scalarType(bindings.getTypeOfSymbolAtLocation(field, member))))
          fail('optional access fallback needs a defined non-null field on its present arm');
        return {op: 'optional-field-fallback', record: lower(member.expression), key: member.name.text,
          otherwise: lower(node.right), type: scalarAt(node)};
      }
    }
    const official = lowerOfficial?.(node, lower);
    if (official !== undefined) return official;
    const awaited = ts.isAwaitExpression(node);
    const call = awaited ? unwrap(node.expression) : node;
    if (!ts.isCallExpression(call)) return;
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
      const opaqueMethod = parameterReceiver && declaration && !declaration.body;
      if (directDispatch && (opaqueMethod || libraryDeclaration(declaration))) {
        const resolved = resolvedParameter(bindings.getTypeAtLocation(node), bindings);
        const type = parameter(resolved);
        // A compiler global namespace is a binding, not a receiver value.
        const global = owner?.declarations?.some(decl =>
          ts.isVariableDeclaration(decl) && ts.isSourceFile(decl.parent.parent.parent)
          && libraryDeclaration(decl));
        if (type && ['number', 'bool', 'text', 'text?'].includes(type)) {
          if (awaited) deferredAwait = true;
          const source = node.getSourceFile();
          const label = linked?.sourceLabel(source) ?? file;
          const at = source.getLineAndCharacterOfPosition(node.getStart(source));
          const atEntry = opaqueMethod ? label + '#' + entry + (awaited ? ':await' : ':call') : label;
          return {op: 'unavailable-call', type, location: `${atEntry}:${at.line + 1}:${at.character + 1}`,
            target: opaqueMethod ? receiver.text + '.' + prop.text : callee.getText(source), operands: [...(!receiver || global ? [] : [lower(receiver)]), ...call.arguments.map(lower)]};
        }
      }
    }
    if (awaited) fail('await requires a defined completion contract');
    const callee = unwrap(node.expression);
    if (!node.questionDotToken && !node.typeArguments?.length && ts.isIdentifier(callee)) {
      const declaration = bindings?.getSymbolAtLocation(callee)?.valueDeclaration;
      const args = node.arguments.map(a => ts.isSpreadElement(a) ? {kind: 'spread', value: lower(a.expression)}
        : {kind: 'value', value: lower(a)});
      if (declaration && ts.isVariableDeclaration(declaration) && declaration.initializer
          && ts.isArrowFunction(unwrap(declaration.initializer)))
        return {op: 'closure-call', name: callee.text, args};
      if (declaration && ts.isFunctionDeclaration(declaration) && declaration.body
          && declaration.getSourceFile() === sf)
        return {op: 'source-call', declaration, ast: sf, label: file, args};
    }
    if (!linked) return;
    const bound = !node.questionDotToken && !node.typeArguments?.length && linked.helper(callee);
    if (!bound) throw new DiagnosticFailure('NORM-ADAPTER-UNSUPPORTED', 'linked call has no closed project function: ' + node.expression.getText());
    return {op: 'linked-call', ...bound, args: node.arguments.map(lower)};

  };
  // Keep each admitted receiver initializer, including unused fields, in
  // source order. A read refers to its acquired slot, never a copied expression.
  const initializerValues = new Map(), startup = [];
  let localSequence = 0;
  for (const initializer of receiverAssembly) {
    const value = emitOperand(lowerExpression(initializer, sf, lowerCall), new Map());
    if (!['number', 'bool', 'text', 'text?'].includes(value.type)) fail('object receiver requires a closed pure scalar initializer');
    if (requiresAcquisition(value.node)) throw new DiagnosticFailure('NORM-ADAPTER-UNSUPPORTED',
      'object receiver initialization requires source-ordered acquisition');
    const name = acquisitionName();
    startup.push({op: 'let', name, value: value.node});
    initializerValues.set(initializer, {type: value.type, node: internal('var', {name})});
  }
  // Describe the actual closure: captured slots first, then invocation
  // arguments. The engine acquires, allocates and calls it, not this adapter.
  function lowerClosedArrow(arrow, lexical, ast, entryScope = false) {
    const returned = scalarAt(arrow.body);
    const scalarDomains = ['number', 'bool', 'text', 'text?'];
    if (ts.isBlock(arrow.body) || !scalarDomains.includes(returned)
        || arrow.typeParameters?.length
        || arrow.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.AsyncKeyword))
      fail('local arrow requires a closed scalar expression');
    const scoped = new Map(lexical), captures = new Map();
    for (const binding of lexical.values()) {
      if (scalarDomains.includes(binding.type)) captures.set(binding.name, binding.type);
    }
    if (entryScope) {
      for (const binding of initializerValues.values()) captures.set(binding.node.name, binding.type);
    }
    const params = [...captures].map(([name, type]) => ({name, type: wire(type)}));
    for (const formal of arrow.parameters) {
      const type = scalarAt(formal.name);
      if (!ts.isIdentifier(formal.name) || formal.name.text === 'this'
          || formal.initializer || formal.questionToken || formal.dotDotDotToken
          || !scalarDomains.includes(type))
        fail('closed arrow needs explicit scalar positional parameters');
      const name = acquisitionName();
      params.push({name, type: wire(type)});
      scoped.set(formal.name.text, {name, type});
    }
    const value = emitOperand(lowerExpression(arrow.body, ast, lowerCall), scoped, entryScope);
    const key = 'arrow_' + helperBodies.size;
    const sourceFile = key + '.ts';
    helperSources.set(sourceFile, ast.text);
    helperBodies.set(key, {params, returns: wire(returned),
      origin: {path: sourceFile, excerpt: arrow.getText(ast)}, body: value.node});
    return {returned, node: internal('allocate_closure', {
      function: key, captures: [...captures.keys()].map(variable),
      ...(arrow.parameters.length ? {arity: arrow.parameters.length} : {}),
    })};
  }
  function lowerNullableCallable(expression, lexical, ast) {
    const source = unwrap(expression);
    if (source.kind === ts.SyntaxKind.NullKeyword) return internal('const', {type: 'ref?', value: null});
    if (ts.isArrowFunction(source)) return lowerClosedArrow(source, lexical, ast).node;
    if (ts.isConditionalExpression(source)) {
      const condition = emitOperand(lowerExpression(source.condition, ast, lowerCall), lexical);
      if (condition.type !== 'bool') fail('callable selection needs a Boolean guard');
      return internal('if', {
        cond: condition.node,
        then: lowerNullableCallable(source.whenTrue, lexical, ast),
        else: lowerNullableCallable(source.whenFalse, lexical, ast),
      });
    }
    const bound = emitOperand(lowerExpression(source, ast, lowerCall), lexical);
    if (bound.type !== 'callable?') fail('returned callable needs a checked nullable closure');
    return bound.node;
  }
  function emitOperand(expr, lexical = names, entryScope = lexical === names) {
    const lowerChild = child => emitOperand(child, lexical, entryScope);
    if (expr.op === 'undefined') return {type: 'undefined', node: internal('value.undefined')};
    if (expr.op === 'make-record') return {type: 'data-record', node: internal('value.data_record', {
      parts: expr.parts.map(part => ({...part, value: lowerChild(part.value).node})),
    })};
    if (expr.op === 'typed-field') {
      const record = lowerChild(expr.record);
      const key = lowerChild(expr.key);
      if (key.type !== 'text') fail('computed data member needs an acquired text key');
      const node = expr.name === undefined
        ? internal('value.field_at', {value: record.node, key: key.node})
        : internal('value.field', {value: record.node, name: expr.name});
      // A bound vector length is an acquired integer proof. Widen the
      // value type to the TS number contract without changing that proof.
      return {type: expr.type, node: record.type === 'number[]' && expr.name === 'length'
        ? asDecimal(node) : node};
    }
    if (expr.op === 'has-field' || expr.op === 'delete-field') {
      const record = lowerChild(expr.record);
      if (record.type !== 'data-record') fail('key observations require a private data record');
      return {type: 'bool', node: internal(expr.op === 'has-field' ? 'value.has_data_field' : 'value.delete_data_field', {
        value: record.node, key: expr.op === 'has-field' ? lowerChild(expr.key).node : slot(expr.key),
      })};
    }
    if (expr.op === 'nominal-test') {
      const record = lowerChild(expr.value);
      if (record.type !== 'data-record') fail('nominal membership needs an acquired object reference');
      return {type: 'bool', node: internal('nominal_type_test', {value: record.node, accepted: [expr.name]})};
    }
    if (expr.op === 'optional-field-fallback') {
      const record = lowerChild(expr.record);
      if (record.type !== 'data-record?') fail('optional field requires a checked nullable data record');
      const fallback = lowerChild(expr.otherwise);
      const name = acquisitionName(), acquired = variable(name);
      // Preserve the receiver acquisition and both lazy arms.
      return {type: expr.type, node: internal('action', {
        returns: wire(expr.type), steps: [{op: 'let', name, value: record.node}, {op: 'return', value:
          internal('if', {cond: internal('reference_present', {value: acquired}),
            then: internal('value.field', {value: acquired, name: expr.key}), else: fallback.node}),
        }],
      })};
    }
    const argumentsFor = args => args.map(arg => ({kind: arg.kind, value: lowerChild(arg.value).node}));
    if (expr.op === 'optional-call-fallback') {
      const callee = lowerChild(expr.callee);
      if (!['callable?', 'local-closure'].includes(callee.type)) fail('optional call needs an acquired callable');
      return {type: expr.type, node: internal('optional_closure', {
        callee: callee.node, arguments: argumentsFor(expr.args), fallback: lowerChild(expr.otherwise).node, returns: wire(expr.type),
      })};
    }
    if (expr.op === 'closure-call') {
      const binding = lexical.get(expr.name);
      if (!binding?.closureReturn || expr.args.length) fail('closed local arrow call requires its acquired zero-argument closure');
      return {type: binding.closureReturn, node: internal('invoke_closure', {
        callee: variable(binding.name), missing: 'TypeError', returns: wire(binding.closureReturn),
      })};
    }
    if (expr.op === 'source-call') {
      const {declaration, ast, label} = expr;
      if (active.has(declaration) || --linkedCallBudget < 0) fail('local helper needs a closed finite call graph');
      if (declaration.asteriskToken || declaration.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword))
        fail('local helper needs a synchronous completion contract');
      const args = argumentsFor(expr.args);
      const returned = helperResult(declaration);
      if (!returned) fail('unsupported local helper result');
      let key = helpers.get(declaration);
      const defaults = [], formals = [];
      const scope = new Map();
      for (let i = 0; i < declaration.parameters.length; i++) {
        const param = declaration.parameters[i];
        const type = scalarAt(param.type);
        if (!type || !ts.isIdentifier(param.name) || param.questionToken || param.dotDotDotToken)
          fail('local helper needs named scalar parameters');
        const name = 'arg_' + i;
        if (param.initializer) {
          active.add(declaration);
          let lowered;
          try { lowered = emitOperand(lowerExpression(param.initializer, ast, lowerCall), scope); }
          finally { active.delete(declaration); }
          if (lowered.type !== type && !(isTextDomain(lowered.type) && isTextDomain(type)))
            fail('default argument needs its checked parameter type');
          defaults.push([i, lowered.node]);
        }
        formals.push({name, type: wire(type)});
        scope.set(param.name.text, {name, type});
      }
      if (key === undefined) {
        key = 'helper_' + helpers.size;
        helpers.set(declaration, key);
        active.add(declaration);
        try {
          const body = lowerHelperBody(declaration, ast, scope, returned);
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
    if (expr.op === 'linked-call') {
      const {declaration, origin} = expr;
      const label = origin.name + '#' + declaration.name?.text;
      if (active.has(declaration)) fail('recursive linked function is not a closed scalar helper: ' + label);
      if (--linkedCallBudget < 0 || active.size >= 128) {
        throw new Error('[NORM-ANALYSIS-INCOMPLETE] linked helper expansion budget exceeded at ' + label);
      }
      if (declaration.asteriskToken || declaration.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword)) {
        fail('linked helper has no synchronous completion contract: ' + label);
      }
      const formals = namedParameters(declaration.parameters);
      if (formals.error || declaration.parameters.length !== expr.args.length) fail('linked helper has wrong arity: ' + label);
      const actuals = expr.args.map(lowerChild);
      const scope = new Map();
      const formalBindings = declaration.parameters.map((param, index) => {
        const type = parameter(declaredParameter(param.type, bindings));
        if (!type || actuals[index].type !== type) fail('linked helper argument is outside the declared value domain: ' + label);
        const name = 'arg_' + index;
        scope.set(param.name.text, {name, type});
        return {name, type: wire(type)};
      });
      const resultType = declaration.type && bindings.getTypeAtLocation(declaration.type);
      const returned = resultType?.flags & ts.TypeFlags.Unknown
        ? helperResult(declaration)
        : parameter(resolvedParameter(resultType, bindings));
      if (!returned) fail('linked helper result is outside the declared value domain: ' + label);
      let key = helpers.get(declaration);
      if (key === undefined) {
        key = 'helper_' + helpers.size;
        helpers.set(declaration, key);
        active.add(declaration);
        try {
          const body = lowerHelperBody(declaration, origin.ast, scope, returned);
          const sourceFile = key + '.ts';
          helperSources.set(sourceFile, origin.ast.text);
          helperBodies.set(key, {params: formalBindings, returns: wire(returned),
            origin: {path: sourceFile, excerpt: declaration.getText(origin.ast)}, body});
        } finally { active.delete(declaration); }
      }
      return {type: returned, node: internal('invoke', {function: key, args: actuals.map(actual => actual.node)})};
    }
    if (expr.op === 'var') {
      const binding = lexical.get(expr.name);
      if (!binding) fail('unbound scalar value ' + expr.name);
      return binding.node ? binding : {type: binding.type, node: internal('var', {name: binding.name})};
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
      const args = expr.args.map(lowerChild);
      if (expr.name === 'trim' && args.length === 1 && ['text', 'text?'].includes(args[0].type))
        return {type: args[0].type, node: internal('value.text_trim', {value: args[0].node})};
      if (expr.name === 'defaultIfBlank' && args.length === 2 && ['text', 'text?'].includes(args[0].type)
          && args[1].type === 'text')
        return {type: 'text', node: internal('value.text_default_if_blank', {value: args[0].node, fallback: args[1].node})};
      fail('unsupported official @normalizer/stdlib text signature');
    }
    if (expr.op === 'text-template') {
      let node = expr.head ? slot(expr.head) : undefined;
      const append = next => { node = node === undefined ? next : concatText(node, next); };
      for (const {value, tail} of expr.spans) {
        const acquired = lowerChild(value);
        const piece = asConcatOperand(acquired);
        if (piece === undefined) fail('template interpolation needs a checked text or Boolean value');
        append(acquired.type === 'text?' ? concatText(slot(''), piece, true) : piece);
        if (tail) append(slot(tail));
      }
      return {type: 'text', node};
    }
    if (expr.op === 'boolean-not') {
      const operand = lowerChild(expr.operand);
      if (operand.type !== 'bool') fail('logical negation in a standalone value requires a Boolean');
      return {type: 'bool', node: internal('not', {value: operand.node})};
    }
    if (expr.op === 'binary' && ['??', '||', '&&'].includes(expr.operator)) {
      const left = lowerChild(expr.left), right = lowerChild(expr.right);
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
      if (expr.operator === '??') fail('nullish fallback requires supported nullable operands');
      if (left.type !== 'bool' || right.type !== 'bool') fail('short circuit needs two declared Boolean values');
      const and = expr.operator === '&&';
      const literal = internal('const', {type: 'bool', value: !and});
      return {type: 'bool', node: internal('if', {
        cond: left.node, then: and ? right.node : literal, else: and ? literal : right.node,
      })};
    }
    if (expr.op === 'binary' && Object.hasOwn(numericOperators, expr.operator)) {
      const [type, operator, negate] = numericOperators[expr.operator];
      const left = lowerChild(expr.left), right = lowerChild(expr.right);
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
      if (!numberPair && !booleanEquality && !textEquality) {
        if (operator === 'eq' && isScalarDomain(left.type) && isScalarDomain(right.type)) {
          const equal = internal('value.strict_scalar_equal', {left: left.node, right: right.node});
          return {type, node: negate ? internal('not', {value: equal}) : equal};
        }
        fail('scalar operations need two numbers or, for strict equality, two supported scalars');
      }
      // Native JS primitive text equality does not share Java object-identity
      // semantics. Its operands are still acquired in source order.
      const args = {left: left.node, right: right.node};
      if (numberPair) {
        const comparison = ({'>=': 'ge', '<=': 'le', '!==': 'ne'})[expr.operator] ?? operator;
        const exact = {add: 'Add', sub: 'Sub', mul: 'Mul', eq: 'Eq', ne: 'Ne',
          lt: 'Lt', le: 'Le', gt: 'Gt', ge: 'Ge'}[comparison];
        return {type, node: internal('exact_decimal_binary', {operator: exact, ...args})};
      }
      const node = internal(textEquality ? 'value.text_equal' : operator, args);
      return {type, node: negate ? internal('not', {value: node}) : node};
    }
    if (expr.op === 'read') {
      const [name, field] = expr.target;
      if (name === 'this' && receiverFields && entryScope) {
        const initializer = expr.target.length === 2 && receiverFields.get(field);
        const value = initializer && initializerValues.get(initializer);
        if (!value) fail('entry receiver field is not a proved acquired scalar: ' + field);
        return value;
      }
      const binding = lexical.get(name);
      if (binding?.record) {
        let declared = binding.record;
        let value = binding.node ?? internal('var', {name: binding.name});
        for (const member of expr.target.slice(1)) {
          const next = typeof declared !== 'string' && declared.fields.get(member);
          if (!next) fail('field does not belong to the checked record path: ' + expr.target.join('.'));
          value = internal('value.field', {value, name: member});
          declared = next;
        }
        return {type: recordFieldDomain(declared), node: value};
      }
      if (expr.target.length !== 2 || field !== 'length' || binding?.type !== 'number[]') {
        fail('length requires a direct declared non-null readonly Vector');
      }
      return {type: 'number', node: asDecimal(internal('value.field', {value: binding.node ?? internal('var', {name: binding.name}), name: 'length'}))};
    }
    if (expr.op === 'array') {
      if (expr.items.some(item => item.op === 'opaque')) fail('readonly Vector literal requires a closed list of numbers');
      const items = expr.items.map(lowerChild);
      if (items.some(item => item.type !== 'number')) fail('readonly Vector literal requires a closed list of numbers');
      return {type: 'number[]', node: internal('value.number_vector', {items: items.map(item => item.node)})};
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
      const isNull = operand => operand.op === 'literal' && operand.type === 'null';
      if (test.type === 'bool' && (yes.type === 'data-record' && isNull(expr.whenFalse)
          || no.type === 'data-record' && isNull(expr.whenTrue))) {
        const absent = internal('const', {type: 'ref?', value: null});
        return {type: 'data-record?', node: internal('if', {cond: test.node,
          then: isNull(expr.whenTrue) ? absent : yes.node, else: isNull(expr.whenFalse) ? absent : no.node})};
      }
      const joined = yes.type === no.type ? yes.type
        : [yes.type, no.type].every(isTextDomain) ? 'text?' : undefined;
      if (test.type !== 'bool' || !joined) fail('conditional requires a Boolean and two matching business value types');
      return {type: joined, node: internal('if', {cond: test.node, then: yes.node, else: no.node})};
    }
    fail('unsupported standalone scalar operation ' + expr.op);
  }
  function returnValue(node, scope, target) {
    if (target.orderedMap) return internal('value.ordered_text_map', {entries: mapEntries(node, scope, fail)});
    const value = emitOperand(lowerExpression(node, target.ast, lowerCall), scope, target.entryScope);
    if (value.type !== target.returns && !(isTextDomain(value.type) && isTextDomain(target.returns)))
      fail('returned expression disagrees with the declared scalar type');
    return value.node;
  }

  // Functions remain separate IR frames. Their return and abrupt completion
  // are interpreted by the engine only when a reached call acquires them.
  function lowerHelperBody(declaration, ast, scope, returns) {
    const [first, ...remaining] = declaration.body.statements;
    const terminal = first && !remaining.length && ts.isReturnStatement(first) &&
      first.expression;
    if (returns === 'callable?') {
      if (!terminal) fail('callable helper requires one returned closure expression');
      return lowerNullableCallable(terminal, scope, ast);
    }
    const target = {ast, returns, entryScope: false};
    if (terminal) return returnValue(terminal, scope, target);
    return internal('action', {returns: wire(returns),
      steps: statements(declaration.body.statements, scope, target)});
  }

  function statements(source, scope, target) {
    const {ast, entryScope} = target;
    const expressionFor = expression => emitOperand(lowerExpression(expression, ast, lowerCall), scope, entryScope);
    const steps = [];
    for (const statement of source) {
      if (ts.isVariableStatement(statement)) {
        if (!(statement.declarationList.flags & (ts.NodeFlags.Const | ts.NodeFlags.Let)))
          fail('scalar blocks require lexical locals');
        for (const local of statement.declarationList.declarations) {
          if (ts.isObjectBindingPattern(local.name) && local.initializer) {
            const captured = expressionFor(local.initializer);
            const name = acquisitionName(), acquired = variable(name);
            steps.push({op: 'let', name, value: captured.node});
            for (const member of local.name.elements) {
              if (member.dotDotDotToken || !ts.isIdentifier(member.name)
                  || member.propertyName && !(ts.isIdentifier(member.propertyName) || ts.isStringLiteral(member.propertyName)))
                fail('record destructure requires explicit named fields');
              const type = scalarAt(member.name);
              if (!type) fail('destructured field needs a supported scalar type');
              const field = (member.propertyName ?? member.name).text;
              const localName = acquisitionName();
              let value = internal('value.field', {value: acquired, name: field});
              if (member.initializer) {
                const read = acquisitionName(), fieldValue = variable(read);
                steps.push({op: 'let', name: read, value});
                value = internal('if', {cond: internal('value.is_undefined', {value: fieldValue}),
                  then: expressionFor(member.initializer).node, else: fieldValue});
              }
              steps.push({op: 'let', name: localName, value});
              scope.set(member.name.text, {name: localName, type});
            }
            continue;
          }
          if (ts.isIdentifier(local.name) && local.initializer && ts.isArrowFunction(unwrap(local.initializer))) {
            const arrow = unwrap(local.initializer);
            if (arrow.parameters.length)
              fail('local arrow requires a closed zero-argument scalar expression');
            const {returned, node} = lowerClosedArrow(arrow, scope, ast, entryScope);
            const name = acquisitionName();
            steps.push({op: 'let', name, value: node});
            scope.set(local.name.text, {name, type: 'local-closure', closureReturn: returned});
            continue;
          }
          if (!ts.isIdentifier(local.name) || !local.initializer)
            fail('scalar local requires a named initializer');
          const value = expressionFor(local.initializer);
          if (value.type === 'opaque-callable') fail('callable inputs require a directly bound receiver');
          const name = acquisitionName();
          steps.push({op: 'let', name, value: value.node});
          scope.set(local.name.text, {name, type: value.type});
        }
      } else if (ts.isReturnStatement(statement) && statement.expression) {
        steps.push({op: 'return', value: returnValue(statement.expression, scope, target)});
      } else if (ts.isThrowStatement(statement)) {
        const thrown = nativeTextErrorConstructor(statement.expression, bindings);
        if (!thrown) fail('native error needs its checked platform constructor and a text argument');
        const payload = expressionFor(thrown.message);
        if (payload.type !== 'text') fail('native error message must be checked text');
        exceptions[thrown.name] = 'text';
        steps.push({op: 'throw', class: thrown.name, payload: payload.node});
      } else if (ts.isExpressionStatement(statement)) {
        const value = expressionFor(statement.expression);
        steps.push({op: 'discard', value: value.node});
      } else if (ts.isIfStatement(statement)) {
        const cond = expressionFor(statement.expression);
        if (cond.type !== 'bool') fail('scalar branch requires a Boolean condition');
        const arm = node => !node ? [] : statements(ts.isBlock(node) ? node.statements : [node], new Map(scope), target);
        steps.push({op: 'branch', condition: cond.node, yes: arm(statement.thenStatement), no: arm(statement.elseStatement)});
      } else if (ts.isSwitchStatement(statement)) {
        const selector = expressionFor(statement.expression);
        if (!isScalarDomain(selector.type)) fail('switch selector needs a supported scalar type');
        const name = acquisitionName(), acquired = variable(name);
        steps.push({op: 'let', name, value: selector.node});
        const cases = [...statement.caseBlock.clauses];
        const arm = clause => {
          if (!clause) return [];
          if (!ts.isReturnStatement(clause.statements.at(-1))) fail('switch clause requires a returning body');
          return statements(clause.statements, new Map(scope), target);
        };
        let chain = arm(cases.find(ts.isDefaultClause));
        for (const clause of cases.filter(ts.isCaseClause).reverse()) {
          const label = expressionFor(clause.expression);
          if (!isScalarDomain(label.type))
            fail('switch label needs a supported scalar type');
          const condition = internal('value.strict_scalar_equal', {left: acquired, right: label.node});
          chain = [{op: 'branch', condition, yes: arm(clause), no: chain}];
        }
        steps.push(...chain);
      } else if (ts.isBlock(statement)) {
        steps.push({op: 'scope', body: statements(statement.statements, new Map(scope), target)});
      } else {
        fail('unsupported statement in scalar module: ' + ts.SyntaxKind[statement.kind]);
      }
    }
    return steps;
  }
  const returns = orderedMap ? 'map<text,text>' : parameter(returnDomain);
  const entryTarget = {ast: sf, returns, orderedMap, entryScope: true};
  const [first, ...remaining] = fn.body.statements;
  const steps = first && !remaining.length && ts.isReturnStatement(first) && first.expression
    ? undefined : statements(fn.body.statements, new Map(names), entryTarget);
  const body = steps || startup.length
    ? {op: 'action', returns: wire(returns),
      steps: [...startup, ...(steps ?? [{op: 'return', value: returnValue(first.expression, names, entryTarget)}])]}
    : returnValue(first.expression, names, entryTarget);
  if (asynchronous && !deferredAwait)
    fail('async entry requires a defined completion contract: ' + entry);
  if (linked) {
    // Bound the number of serialized operations across all function bodies.
    const outstanding = [body, ...helperBodies.values()];
    let remainingNodes = 65_536;
    while (outstanding.length) {
      const next = outstanding.pop();
      if (--remainingNodes < 0) {
        throw new Error('[NORM-ANALYSIS-INCOMPLETE] linked result size budget exceeded at ' + file + '#' + entry);
      }
      if (next !== null && typeof next === 'object') {
        for (const value of Object.values(next)) outstanding.push(value);
      }
    }
  }
  const types = Object.fromEntries(Array.from(boundRecords.values(), record => [record.name, {
    fields: Object.fromEntries(Array.from(record.fields, ([name, field]) => [name, recordFieldDomain(field)])),
  }]));
  return projectInput(file, entry, params, returnDomain, orderedMap, returns, body, fn.getText(sf), {
    types, helperBodies, helperSources, numericWire: true, ...(Object.keys(exceptions).length && {exceptions}),
  });
}

function projectInput(file, entry, params, returnDomain, orderedMap, returns, body, excerpt, typed = {}) {
  const binding = 'run';
  const moduleFile = 'Module.ts';
  const wireType = param => param.record ? param.record.wire : typed.numericWire ? valueType(param.domain) : param.domain === 'number' ? 'number' : valueType(param.domain);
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
        position: param.position, type: param.record?.name ?? parameter(param.domain),
      }])),
    }},
    functions: {...Object.fromEntries(typed.helperBodies ?? []), run: {
      params: params.map(param => ({name: param.name, type: wireType(param)})),
      returns: returns === 'void' ? 'unit' : orderedMap ? 'map<text,text>' : !typed.numericWire && returnDomain === 'number' ? 'number' : valueType(returnDomain), origin: {path: moduleFile, excerpt},
      body,
    }},
  }};
}

/** Parse, type-check and lower without selecting an execution transport. */
export function lowerModule(root, locator) {
  const {file, name: entry} = entryLocator(locator, fail);
  if (!file.endsWith('.ts') || file.endsWith('.d.ts')) fail('standalone entry must be an executable .ts source file');
  const resolveProjectSource = projectSources(root);
  const sourceEntry = resolveProjectSource(file);
  const {declared, name, path} = sourceEntry;
  if (!path.endsWith('.ts') || path.endsWith('.d.ts')) fail('standalone .ts entry must resolve to an executable .ts source file');
  const source = readSourceText(path, name);
  const rootReceiver = entry.includes('.');
  const linked = rootReceiver || hasProjectImports(source, declared)
    ? checkedProjectModules(sourceEntry, resolveProjectSource, fail, {rootReceiver}) : undefined;
  const {binding, project, moduleFile, helperSources} = compile(source, name, entry, declared, linked);
  return {entry: binding, project, origins: [[moduleFile, source], ...(helperSources ?? [])]};
}
