// Lower an observed module entry in source order. An await binds the
// completion of the request it waits for. Inputs bind to actual formals.
import ts from 'typescript';
import { expectCondition, panic } from '../diagnostics/internal.mjs';
import { closedErrorDeclaration, normalizerMarkers, rejectionNames, retainStateField, singleAnnotatedBinding, stateBinding } from './module-projection.mjs';
import { definedModuleExport, exactDecimalToken, exactIntegerLiteral, expandLiteralArguments, isLocalExportList, isNullableTextType, parseSourceModule, staticMemberName, textWireValue, unreferencedName, unwrapParens } from './source-syntax.mjs';
import { localDirectives } from './local-directives.mjs';
import { assertTypeScript, callableInput, typeScriptProgram } from './typed-module.mjs';
import { isOfficialNamespaceImport, standardCalls } from './standard-library.mjs';

function fail(message) {
  throw new Error(`SCENARIO_MODULE_INPUT: ${message}`);
}

const parameterAliases = new Map([['boolean', 'bool'], ['string', 'text']]);
export const eventScalarTypes = {bool: 'bool', text: 'text?', 'text?': 'text?', number: 'decimal', void: 'unit'};
function hostType(node, checker) {
  if (!node) fail('entry and external bindings require explicit types');
  const declared = checker.getTypeAtLocation(node);
  if (isNullableTextType(declared)) return 'text?';
  const completion = checker.getAwaitedType(declared);
  if (completion && completion !== declared)
    fail(`await requires a bound external task to supply the completion value of ${node.getText()}`);
  const written = ts.isTypeOperatorNode(node) && node.operator === ts.SyntaxKind.ReadonlyKeyword ? node.type : node;
  if (ts.isArrayTypeNode(written)) return hostType(written.elementType, checker) + '[]';
  const type = node.getText();
  if (!/^[A-Za-z_$][\w$]*$/.test(type)) fail(`unsupported module type ${type}`);
  return parameterAliases.get(type) ?? type;
}

function closedFormals(formals, role, checker, domain = p => hostType(p.type, checker)) {
  return formals.filter(p => !(ts.isIdentifier(p.name) && p.name.text === 'this')).map((p, index) => {
    if (!ts.isIdentifier(p.name) || p.dotDotDotToken || p.questionToken || p.initializer) {
      fail(`${role} requires named required parameters, found ${p.getText()}`);
    }
    return {name: p.name.text, type: domain(p, index), declaration: p};
  });
}

export function readModuleEvent(modulePath, text, entryName, physicalPath = modulePath, options = {}) {
  const sf = options.parsed ?? parseSourceModule(physicalPath, text, modulePath);
  const {checker, errors} = typeScriptProgram(physicalPath, sf, fail, {
    allowOfficial: sf.statements.some(isOfficialNamespaceImport),
  });
  const symbol = node => {
    const shorthand = node.parent && ts.isShorthandPropertyAssignment(node.parent)
      && node.parent.name === node;
    return (shorthand ? checker.getShorthandAssignmentValueSymbol(node.parent)
      : checker.getSymbolAtLocation(node))?.valueDeclaration;
  };
  function scalarDomain(declared) {
    const alternatives = declared.isUnion() ? declared.types : [declared];
    for (const [flag, domain] of [[ts.TypeFlags.StringLike, 'text'],
      [ts.TypeFlags.BooleanLike, 'bool'], [ts.TypeFlags.NumberLike, 'number']]) {
      if (alternatives.every(type => (type.flags & flag) !== 0)) return domain;
    }
  }
  function formalDomain(declaration) {
    return scalarDomain(checker.getTypeAtLocation(declaration.type)) ?? hostType(declaration.type, checker);
  }
  function sourceRecord(declared) {
    const [alias] = declared.aliasSymbol?.declarations ?? [];
    if (alias?.getSourceFile() === sf && ts.isTypeAliasDeclaration(alias) && ts.isTypeLiteralNode(alias.type))
      return alias.name.text;
  }
  function resolvedPortDomain(type) {
    const seen = new Set();
    let dimensions = '';
    while (type && !seen.has(type)) {
      const domain = isNullableTextType(type) ? 'text?'
        : type.flags & ts.TypeFlags.Void ? 'void' : scalarDomain(type) ?? sourceRecord(type);
      if (domain) return domain + dimensions;
      if (!checker.isArrayType(type)) break;
      seen.add(type);
      dimensions += '[]';
      [type] = checker.getTypeArguments(type);
    }
    fail('external port requires a closed business type');
  }
  function portDomain(written, resolved) {
    return written && checker.getTypeAtLocation(written) === resolved
      ? hostType(written, checker)
      : resolvedPortDomain(resolved);
  }
  function entryDomain(parameter) {
    const declared = parameter.type && checker.getTypeAtLocation(parameter.type);
    if (synchronous && callableInput(parameter, checker, type => isNullableTextType(type) ? 'text?' : scalarDomain(type))) {
      openReceivers.set(parameter, declared?.aliasSymbol);
      return 'unknown';
    }
    if (declared?.isUnion() && declared.types.length === 2
        && declared.types.some(member => member.flags & ts.TypeFlags.Null)) {
      const name = sourceRecord(checker.getNonNullableType(declared));
      if (name) return name + '?';
    }
    return hostType(parameter.type, checker);
  }
  const lowerOfficial = standardCalls(checker, fail);
  const types = Object.create(null), states = Object.create(null), parameters = Object.create(null);
  const typedIRReads = new Set();
  const inputs = new Map(), externalReceivers = new Map(), stateDeclarations = new Map();
  const ports = [];
  const openReceivers = new Map();
  const fn = definedModuleExport(sf, entryName, fail);
  const async = fn.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword);
  // A local directive can prove definite assignment later in this pass.
  // It cannot make another source type or syntax error valid.
  const earlyErrors = errors.filter(d => d.code !== 2454);
  if (earlyErrors.length) assertTypeScript(sf, checker, earlyErrors, fail);
  // Module dispatch can require a synchronous entry; scenario dispatch
  // otherwise follows the source declaration.
  const synchronous = options.synchronous === true || !async;
  if (synchronous) {
    if (fn.asteriskToken || async || fn.type?.kind !== ts.SyntaxKind.VoidKeyword) {
      fail('selected synchronous event requires an explicitly void exported function');
    }
  } else if (fn.asteriskToken) {
    fail('entry needs an exported async function');
  }
  function promiseValue(type, allowed = undefined) {
    if (!type || !ts.isTypeReferenceNode(type) || type.typeName.getText() !== 'Promise' ||
        type.typeArguments?.length !== 1 ||
        !checker.getSymbolAtLocation(type.typeName)?.declarations?.some(d => d.getSourceFile().isDeclarationFile) ||
        (allowed && type.typeArguments[0].kind !== allowed)) {
      fail('awaited external port requires a closed Promise<Element>');
    }
    return type.typeArguments[0];
  }
  const result = synchronous ? 'void'
    : hostType(promiseValue(fn.type, options.valueResult ? undefined : ts.SyntaxKind.VoidKeyword), checker);
  for (const [position, p] of closedFormals(fn.parameters, modulePath + '#' + entryName, checker, entryDomain).entries()) {
    parameters[p.name] = {position, type: p.type};
    inputs.set(p.name, p.declaration);
  }
  const openTypes = new Set(openReceivers.values());
  for (const st of sf.statements) {
    const marks = normalizerMarkers(st, message =>
      fail(`event host marks must attach to one declaration with a valid role: ${message}`));
    if (ts.isTypeAliasDeclaration(st) && ts.isTypeLiteralNode(st.type) && !unreferencedName(st.name, sf)
        && !openTypes.has(checker.getSymbolAtLocation(st.name))) {
      const fields = Object.create(null);
      for (const field of st.type.members) {
        if (!ts.isPropertySignature(field) || !ts.isIdentifier(field.name) || field.questionToken ||
            Object.hasOwn(fields, field.name.text)) fail('record types require distinct named typed fields');
        if (!field.type) fail('record fields require explicit types');
        fields[field.name.text] = hostType(field.type, checker);
      }
      types[st.name.text] = {fields};
    }
    if (!marks.size) {
      if (ts.isFunctionDeclaration(st) || ts.isTypeAliasDeclaration(st) || ts.isInterfaceDeclaration(st)
          || isLocalExportList(st) || isOfficialNamespaceImport(st)
          || closedErrorDeclaration(st, checker, sf)
          || ts.isClassDeclaration(st) && !st.members.length
            && !st.heritageClauses?.length && !st.modifiers?.some(ts.isDecorator)) continue;
      if (synchronous && ts.isVariableStatement(st)) {
        fail('synchronous event module data requires a declared source role, such as @N entryState');
      }
      fail('event module cannot skip host installation or executable module initialization');
    }
    if (st !== fn && marks.size === 1 && marks.has('componentProp') && ts.isFunctionDeclaration(st)
        && st.body && !st.parameters.length && !st.asteriskToken
        && !st.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.AsyncKeyword)) continue;
    if (!ts.isVariableStatement(st) || marks.size !== 1 || marks.has('componentProp')) { panic.unexpected("coverage blind spot: frontend/module-event.mjs:135:88"); }
    const declaration = singleAnnotatedBinding(st, 'a host declaration must mark one named binding', fail);
    const root = declaration.name.text;
    if (marks.has('entryState')) {
      stateDeclarations.set(root, declaration);
      states[root] = {kind: 'state', ...stateBinding(declaration, root, modulePath, checker)};
      continue;
    }
    if (!st.modifiers?.some(m => m.kind === ts.SyntaxKind.DeclareKeyword) || !declaration.type ||
        !ts.isTypeReferenceNode(declaration.type) || declaration.initializer) {
      fail('@N external requires a declared receiver with a closed interface');
    }
    const declarations = checker.getSymbolAtLocation(declaration.type.typeName)?.declarations;
    const iface = declarations?.length === 1 && declarations[0];
    if (!iface || iface.getSourceFile() !== sf || !ts.isInterfaceDeclaration(iface)) {
      fail('@N external receiver requires one source interface');
    }
    const receiverType = checker.getTypeAtLocation(declaration.type);
    if (receiverType.getCallSignatures().length || receiverType.getConstructSignatures().length
        || checker.getIndexInfosOfType(receiverType).length) {
      fail('@N external interface requires named, required methods');
    }
    const methods = new Map();
    externalReceivers.set(declaration, methods);
    for (const member of checker.getPropertiesOfType(receiverType)) {
      const signatures = checker.getTypeOfSymbolAtLocation(member, declaration.name).getCallSignatures();
      if (!signatures.length) fail('@N external interface requires named, required methods');
      for (const signature of signatures) {
        const method = signature.getDeclaration();
        if (!method || method.getSourceFile() !== sf || !ts.isMethodSignature(method)
            || !ts.isIdentifier(method.name) || method.questionToken || method.typeParameters?.length) {
          fail('@N external interface requires named, required methods');
        }
        const synchronousPort = method.type?.kind === ts.SyntaxKind.VoidKeyword;
        const resultType = checker.getReturnTypeOfSignature(signature);
        const returns = synchronousPort ? 'void'
          : portDomain(promiseValue(method.type), checker.getAwaitedType(resultType));
        const params = closedFormals(method.parameters, 'external port', checker, (parameter, index) =>
          portDomain(parameter.type, checker.getTypeOfSymbolAtLocation(signature.parameters[index], declaration.name)));
        const port = {
          id: 'port_' + ports.length, endpoint: modulePath + '#' + root + '.' + method.name.text,
          excerpt: method.getText(sf), params: params.map(({name, type}) => ({name, type})),
          returns, effect: synchronousPort ? 'sync' : 'async-barrier',
          throws: rejectionNames(method, checker, sf, fail),
        };
        methods.set(method, port);
        ports.push(port);
      }
    }
  }
  function scalarRecord(type) {
    return Object.hasOwn(types, type)
      && Object.values(types[type].fields).every(domain => Object.hasOwn(eventScalarTypes, domain) && domain !== 'void');
  }
  const nestedState = Object.values(states).some(state => Object.values(state.fields).some(field => typeof field === 'object'));
  const borrowedInputs = new Set(Object.entries(parameters).filter(([, {type}]) =>
    synchronous && nestedState && scalarRecord(type))
    .map(([name]) => name));
  const sourceNames = new Set();
  function collectSourceNames(node) {
    if (ts.isIdentifier(node)) sourceNames.add(node.text);
    ts.forEachChild(node, collectSourceNames);
  }
  collectSourceNames(sf);
  let serial = 0;
  const local = () => {
    let name;
    do {
      name = 'observed_' + serial++;
    } while (sourceNames.has(name));
    return name;
  };
  const variable = (name) => ({ op: 'var', name });
  function localObject(node, scope) {
    node = unwrapParens(node);
    if (!ts.isIdentifier(node)) return;
    const declaration = symbol(node);
    if (borrowedInputs.has(node.text) && inputs.get(node.text) === declaration) return true;
    const slot = scope.get(node.text);
    return slot?.localObject && declaration === slot.declaration;
  }
  function localFieldDomain(node) {
    const type = checker.getTypeAtLocation(node);
    return scalarDomain(type) ?? (isNullableTextType(type) ? 'text?' : undefined);
  }
  function stateRecordValue(value) {
    if (value.op !== 'source.state_value') return false;
    const [root, ...path] = value.path;
    const field = path.reduce((fields, name) => fields?.[name], states[root].fields);
    return typeof field === 'object';
  }
  function localObjectValue(node, value, scope) {
    if (localObject(node, scope) || stateRecordValue(value)) return true;
    if (value.op === 'invoke') return helpers.get(value.function)?.localObject;
    const expression = unwrapParens(node);
    return value.op === 'if' && ts.isConditionalExpression(expression)
      && localObjectValue(expression.whenTrue, value.then, scope)
      && localObjectValue(expression.whenFalse, value.else, scope);
  }
  // The only callback available in a value expression reads invariant P.
  // State, port and task effects are emitted by sequence at their own site.
  function lowerValue(n, scope) {
    n = unwrapParens(n);
    if (ts.isIdentifier(n)) {
      const declaration = symbol(n);
      if (inputs.get(n.text) === declaration && declaration) return variable(n.text);
      const slot = scope.get(n.text);
      if (!slot || declaration !== slot.declaration) fail('unbound local ' + n.text);
      if (slot.task) fail('task binding must be consumed by await: ' + n.text);
      if (slot.recordFields) fail('local record reference cannot escape its synchronous scope: ' + n.text);
      if (slot.assignedByDirective) typedIRReads.add(n.getStart(sf));
      return variable(slot.transport ?? n.text);
    }
    if (inActionScope() && ts.isCallExpression(n)) {
      const official = lowerOfficial(n, arg => lowerValue(arg, scope));
      if (official?.name === 'currentTimeMillis' && !official.args.length)
        return {op: 'widen_integer', value: {op: 'source.clock'}};
      if (official?.name === 'trim') return {op: 'value.text_trim', value: official.args[0]};
      const unavailable = unavailableSourceCall(n, scope);
      if (unavailable) return unavailable;
      const resolved = localHelperCall(n, scope);
      if (resolved) return resolved;
    }
    const number = exactIntegerLiteral(n, sf);
    if (number !== undefined)
      return {op: 'widen_integer', value: {op: 'const', type: 'number', value: number}};
    const decimal = exactDecimalToken(n, sf);
    if (decimal) return {op: 'const', type: 'decimal', value: decimal};
    if (n.kind === ts.SyntaxKind.FalseKeyword || n.kind === ts.SyntaxKind.TrueKeyword)
      return { op: 'const', type: 'bool', value: n.kind === ts.SyntaxKind.TrueKeyword };
    if (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n)) {
      return {op: 'const', type: 'text?', value: textWireValue(n.text)};
    }
    if (n.kind === ts.SyntaxKind.NullKeyword) return {op: 'const', type: 'text?', value: null};
    if (result === 'number[]' && ts.isArrayLiteralExpression(n)
        && n.elements.every(item => checker.getTypeAtLocation(item).flags & ts.TypeFlags.NumberLike)) {
      return {op: 'value.number_vector', items: n.elements.map(item => lowerValue(item, scope))};
    }
    if (ts.isPrefixUnaryExpression(n) && n.operator === ts.SyntaxKind.ExclamationToken
        && checker.getTypeAtLocation(n.operand).flags & ts.TypeFlags.BooleanLike) {
      return {op: 'not', value: lowerValue(n.operand, scope)};
    }
    if ((ts.isPropertyAccessExpression(n) || ts.isElementAccessExpression(n)) && n.questionDotToken)
      fail('optional event member access requires a checked fallback');
    const member = staticMemberName(n);
    if (member !== undefined) {
      const objectField = object => {
        const returns = eventScalarTypes[localFieldDomain(n)];
        if (!returns) fail('local event object field requires a checked scalar type');
        return {op: 'object_field', object, field: member, returns};
      };
      if (localObject(n.expression, scope)) return objectField(lowerValue(n.expression, scope));
      const fields = [];
      let root = n, name;
      while ((name = staticMemberName(root)) !== undefined) {
        fields.unshift(name);
        root = unwrapParens(root.expression);
      }
      if (ts.isIdentifier(root)) {
        const slot = scope.get(root.text);
        if (slot?.recordFields && symbol(root) === slot.declaration) {
          const field = fields.length === 1 && slot.recordFields.get(fields[0]);
          if (!field) panic.unexpected("coverage blind spot: frontend/module-event.mjs:224:23");
          return variable(field);
        }
      }
      if (ts.isIdentifier(root) && stateDeclarations.has(root.text)
          && symbol(root) === stateDeclarations.get(root.text)) {
        return {op: 'source.state_value', path: [root.text, ...fields]};
      }
      const value = lowerValue(n.expression, scope);
      return localObjectValue(n.expression, value, scope) ? objectField(value) : {op: 'value.field', value, name: member};
    }
    if (ts.isConditionalExpression(n)) {
      const cond = lowerValue(n.condition, scope);
      const then = lowerValue(n.whenTrue, scope);
      const otherwise = lowerValue(n.whenFalse, scope);
      return { op: 'if', cond, then, else: otherwise };
    }
    if (ts.isBinaryExpression(n)) {
      const operator = n.operatorToken.kind;
      if (operator === ts.SyntaxKind.QuestionQuestionToken) {
        const selected = unwrapParens(n.left);
        if ((ts.isPropertyAccessExpression(selected) || ts.isElementAccessExpression(selected)) && selected.questionDotToken) {
          const source = unwrapParens(selected.expression);
          const key = ts.isPropertyAccessExpression(selected) ? selected.name.text
            : ts.isStringLiteral(selected.argumentExpression) ? selected.argumentExpression.text : undefined;
          const owner = checker.getNonNullableType(checker.getTypeAtLocation(source));
          const field = key !== undefined && checker.getPropertyOfType(owner, key);
          const record = types[sourceRecord(owner)];
          if (!ts.isIdentifier(source) || !record || !field || !Object.hasOwn(record.fields, key)
              || !scalarDomain(checker.getTypeAtLocation(n))) {
            fail('optional event member access needs an acquired record and a checked scalar fallback');
          }
          // A frame slot already holds the receiver. The missing branch never
          // reads its member, and the selected fallback is acquired once.
          const receiver = lowerValue(source, scope);
          const cond = {op: 'reference_present', value: receiver};
          const member = localObject(source, scope)
            ? {op: 'object_field', object: receiver, field: key, returns: eventScalarTypes[localFieldDomain(selected)]}
            : {op: 'value.field', value: receiver, name: key};
          const fallback = lowerValue(n.right, scope);
          const fieldType = checker.getTypeOfSymbolAtLocation(field, selected);
          const then = isNullableTextType(fieldType)
            ? {op: 'value.text_null_fallback', value: member, fallback}
            : member;
          return {op: 'if', cond, then, else: fallback};
        }
      }
      const compare = [ts.SyntaxKind.EqualsEqualsEqualsToken, ts.SyntaxKind.ExclamationEqualsEqualsToken].includes(operator);
      const checked = (node, flag) => {
        const type = checker.getTypeAtLocation(node);
        return (type.isUnion() ? type.types : [type]).every(part => part.flags & flag);
      };
      const pairIn = flags => [n.left, n.right].every(child => checked(child, flags));
      const textOrNull = ts.TypeFlags.StringLike | ts.TypeFlags.Null;
      if (operator === ts.SyntaxKind.QuestionQuestionToken && pairIn(textOrNull)) {
        return {op: 'value.text_null_fallback',
          value: lowerValue(n.left, scope), fallback: lowerValue(n.right, scope)};
      }
      if (compare && pairIn(textOrNull)) {
        const equal = {op: 'value.text_equal', left: lowerValue(n.left, scope), right: lowerValue(n.right, scope)};
        return operator === ts.SyntaxKind.ExclamationEqualsEqualsToken ? {op: 'not', value: equal} : equal;
      }
      if ([ts.SyntaxKind.AmpersandAmpersandToken, ts.SyntaxKind.BarBarToken].includes(operator)
          && [n.left, n.right].every(child => checker.getTypeAtLocation(child).flags & ts.TypeFlags.BooleanLike)) {
        const and = operator === ts.SyntaxKind.AmpersandAmpersandToken;
        const fallback = {op: 'const', type: 'bool', value: !and};
        const right = lowerValue(n.right, scope);
        return {op: 'if', cond: lowerValue(n.left, scope),
          then: and ? right : fallback, else: and ? fallback : right};
      }
      const numeric = new Map([
        [ts.SyntaxKind.PlusToken, 'Add'], [ts.SyntaxKind.MinusToken, 'Sub'],
        [ts.SyntaxKind.AsteriskToken, 'Mul'],
        [ts.SyntaxKind.GreaterThanToken, 'Gt'], [ts.SyntaxKind.GreaterThanEqualsToken, 'Ge'],
        [ts.SyntaxKind.LessThanToken, 'Lt'], [ts.SyntaxKind.LessThanEqualsToken, 'Le'],
        [ts.SyntaxKind.EqualsEqualsEqualsToken, 'Eq'], [ts.SyntaxKind.ExclamationEqualsEqualsToken, 'Ne'],
      ]).get(operator);
      if (numeric && pairIn(ts.TypeFlags.NumberLike))
        return {op: 'exact_decimal_binary', operator: numeric, left: lowerValue(n.left, scope), right: lowerValue(n.right, scope)};
      if (compare && pairIn(ts.TypeFlags.BooleanLike)) {
        const equal = {op: 'eq', left: lowerValue(n.left, scope), right: lowerValue(n.right, scope)};
        return operator === ts.SyntaxKind.ExclamationEqualsEqualsToken ? {op: 'not', value: equal} : equal;
      }
    }
    fail('unlowered event value: ' + ts.SyntaxKind[n.kind]);
  }
  const directives = localDirectives(sf, fn.body);
  const active = new Set([fn]);
  // Helpers have their own action body even when the selected entry settles.
  const inActionScope = () => synchronous || active.size > 1;
  const helperKeys = new Map(), helpers = new Map();
  let nextHelper = 0;
  const voidReturn = () => ({op: 'return', value: {op: 'const', type: 'unit', value: null}});
  function externalCall(call) {
    if (!ts.isCallExpression(call) || call.typeArguments?.length) return;
    const callee = unwrapParens(call.expression);
    if (!ts.isPropertyAccessExpression(callee) || callee.questionDotToken || !ts.isIdentifier(callee.expression)) return;
    // The bound port has a required method, so optional invocation still calls it.
    const methods = externalReceivers.get(symbol(callee.expression));
    return methods?.get(checker.getResolvedSignature(call)?.getDeclaration());
  }
  function lowerPortArguments(call, scope) {
    return expandLiteralArguments(call.arguments).map(arg => lowerValue(arg, scope));
  }
  function unavailableSourceCall(call, scope) {
    if (call.questionDotToken || call.arguments.some(ts.isSpreadElement)) return;
    const target = unwrapParens(call.expression);
    const member = target.questionDotToken ? undefined : staticMemberName(target);
    if (member === undefined) return;
    const receiver = unwrapParens(target.expression);
    if (!ts.isIdentifier(receiver) || !openReceivers.has(symbol(receiver))) return;
    const declaration = checker.getResolvedSignature(call)?.getDeclaration();
    if (!declaration || declaration.body) return;
    const type = checker.getTypeAtLocation(call);
    const domain = scalarDomain(type)
      ?? (type.flags & ts.TypeFlags.Void ? 'void' : isNullableTextType(type) ? 'text?' : undefined);
    const returns = domain && eventScalarTypes[domain];
    if (!returns) fail('source call needs a supported result at ' + target.getText(sf));
    const {line, character} = sf.getLineAndCharacterOfPosition(call.getStart(sf));
    return {op: 'source.unavailable_call', target: target.getText(sf), returns,
      location: `${modulePath}#${entryName}:call:${line + 1}:${character + 1}`,
      operands: [lowerValue(receiver, scope), ...call.arguments.map(arg => lowerValue(arg, scope))]};
  }
  function localHelperCall(call, scope, {discard = false, asyncBody = false} = {}) {
    if (call.questionDotToken || call.arguments.some(ts.isSpreadElement)) return;
    const target = unwrapParens(call.expression);
    const helper = ts.isIdentifier(target) ? symbol(target) : undefined;
    if (!helper || !ts.isFunctionDeclaration(helper) || helper.getSourceFile() !== sf || !helper.body
        || helper.asteriskToken || !helper.type) return;
    const asynchronous = Boolean(helper.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword));
    if (asynchronous !== asyncBody) return;
    if (active.has(helper)) fail('recursive event helper is not in the closed call graph');
    const generic = Boolean(helper.typeParameters?.length);
    const signature = generic && checker.getResolvedSignature(call);
    if (generic && signature?.getDeclaration() !== helper) return;
    const inferred = generic && checker.getReturnTypeOfSignature(signature);
    const resultType = generic && (asyncBody ? checker.getAwaitedType(inferred) : inferred);
    const returns = generic ? (resultType.flags & ts.TypeFlags.Void ? 'void' : scalarDomain(resultType))
      : (asyncBody ? hostType(promiseValue(helper.type), checker) : formalDomain(helper));
    const privateRecord = !asyncBody && Object.hasOwn(types, returns);
    if ((!asyncBody && (returns === 'void') !== discard)
        || (!privateRecord && !['number', 'bool', 'text', 'void'].includes(returns))) return;
    const domain = generic ? (_, index) => {
      const formal = signature.parameters[index];
      return formal && scalarDomain(checker.getTypeOfSymbolAtLocation(formal, call));
    } : formalDomain;
    const params = closedFormals(helper.parameters, 'local helper', checker, domain);
    if (params.some(param => !param.type)) return;
    if (params.length !== call.arguments.length) fail('local helper argument count does not match');
    for (const [index, param] of params.entries()) {
      if (Object.hasOwn(types, param.type) && localObject(call.arguments[index], scope)) param.type = 'ref?';
    }
    const args = call.arguments.map(argument => lowerValue(argument, scope));
    let instances = helperKeys.get(helper);
    if (!instances) {
      instances = new Map();
      helperKeys.set(helper, instances);
    }
    // The front end checks the source specialization. A frame may be reused
    // only when the instantiated arguments and result use the same domains.
    const transport = JSON.stringify([returns, ...params.map(param => param.type)]);
    let key = instances.get(transport);
    if (!key) {
      localDirectives(sf, helper.body).requireConsumed();
      key = 'event_helper_' + nextHelper++;
      instances.set(transport, key);
      const frame = new Map();
      const formals = params.map(param => {
        const name = local();
        frame.set(param.name, {declaration: param.declaration, transport: name, localObject: param.type === 'ref?'});
        return {name, type: param.type};
      });
      active.add(helper);
      const carriedResult = privateRecord ? 'ref?' : returns;
      const mutableRecord = privateRecord && scalarRecord(returns);
      const body = sequence(helper.body, undefined, undefined, frame, new Set(), helper.body.statements,
        carriedResult, false, mutableRecord);
      active.delete(helper);
      if (returns === 'void') body.push(voidReturn());
      helpers.set(key, {formals, returns: carriedResult, localObject: mutableRecord,
        steps: body, excerpt: helper.getText(sf)});
    }
    return {op: 'invoke', function: key, args};
  }
  function emitDetachedInvocation({function: target, args}, steps) {
    // Source arguments belong to the caller, before the async body begins.
    const acquired = args.map(value => {
      const name = local();
      steps.push({op: 'let', name, value});
      return name;
    });
    steps.push({op: 'invoke_detached', function: target, args: acquired});
  }
  function logicalGuard(left, acquired, operator) {
    const type = checker.getTypeAtLocation(left);
    const nullish = operator === ts.SyntaxKind.QuestionQuestionEqualsToken;
    if (nullish && scalarDomain(type)) return {op: 'const', type: 'bool', value: false};
    const nullable = type.isUnion() && type.types.some(t => t.flags & ts.TypeFlags.Null);
    if (!(type.types ?? [type]).every(t =>
      t.flags & (ts.TypeFlags.Null | ts.TypeFlags.StringLike))) fail('logical assignment needs text or nullable text');
    const eq = value => ({op: 'value.text_equal', left: acquired, right: {op: 'const', type: 'text?', value}});
    return nullish ? eq(null) : nullable ? {op: 'or', left: eq(null), right: eq('')} : eq('');
  }
  function acquireLocalRecord(literal, scope, steps) {
    const fields = new Map();
    for (const property of literal.properties) {
      const initializer = ts.isShorthandPropertyAssignment(property) ? property.name
        : ts.isPropertyAssignment(property) ? property.initializer : undefined;
      if (!initializer || !ts.isIdentifier(property.name)
          || property.name.text === '__proto__' || fields.has(property.name.text)) {
        fail('local record requires plain unique initialized fields');
      }
      const slot = local();
      steps.push({op: 'let', name: slot, value: lowerValue(initializer, scope)});
      fields.set(property.name.text, slot);
    }
    return fields;
  }
  function constructLocalRecord(fields) {
    return {op: 'construct_record', nominal: '<structural-data-record>',
      arguments: Array.from(fields.values(), variable),
      field_arguments: Array.from(fields.keys(), (field, index) => [field, index])};
  }
  function countedLoop(statement, scope) {
    const {initializer, condition, incrementor} = statement;
    if (!initializer || !ts.isVariableDeclarationList(initializer)
        || !(initializer.flags & ts.NodeFlags.Let) || initializer.declarations.length !== 1
        || !condition || !ts.isBinaryExpression(condition) || !incrementor
        || !(ts.isPrefixUnaryExpression(incrementor) || ts.isPostfixUnaryExpression(incrementor))) return;
    const [counter] = initializer.declarations;
    const tested = unwrapParens(condition.left);
    const updated = unwrapParens(incrementor.operand);
    if (!counter.initializer || !ts.isIdentifier(counter.name) || !ts.isIdentifier(tested)
        || !ts.isIdentifier(updated) || symbol(tested) !== counter || symbol(updated) !== counter) return;
    const increasing = incrementor.operator === ts.SyntaxKind.PlusPlusToken;
    const operator = condition.operatorToken.kind;
    const strict = operator === (increasing ? ts.SyntaxKind.LessThanToken : ts.SyntaxKind.GreaterThanToken);
    const inclusive = operator === (increasing ? ts.SyntaxKind.LessThanEqualsToken : ts.SyntaxKind.GreaterThanEqualsToken);
    if ((!increasing && incrementor.operator !== ts.SyntaxKind.MinusMinusToken) || (!strict && !inclusive)) return;
    const start = exactIntegerLiteral(counter.initializer, sf);
    const end = exactIntegerLiteral(condition.right, sf);
    if (start === undefined || end === undefined
        || !Number.isSafeInteger(Number(start)) || !Number.isSafeInteger(Number(end))) return;
    // Prove a finite bound without executing the source test or body here.
    const distance = (BigInt(end) - BigInt(start)) * (increasing ? 1n : -1n) + BigInt(inclusive);
    const bound = Number(distance > 0n ? distance : 0n);
    if (!Number.isSafeInteger(bound)) panic.capacity('event loop bound exceeds exact transport range');
    const name = local();
    const frame = new Map(scope);
    frame.set(counter.name.text, {declaration: counter, transport: name});
    const unit = {op: 'widen_integer', value: {op: 'const', type: 'number', value: '1'}};
    const update = {op: 'assign_local', name, value: {
      op: 'exact_decimal_binary', operator: increasing ? 'Add' : 'Sub', left: variable(name), right: unit,
    }};
    return {bound, frame, setup: {op: 'let', name, value: lowerValue(counter.initializer, scope)},
      condition: lowerValue(condition, frame), update};
  }
  function sequence(block, caught, caughtTypes, enclosing = new Map(), outstanding = new Set(),
      statements = block.statements, returns = result, inLoop = false, mutableRecord = false) {
    const action = inActionScope();
    const scope = new Map(enclosing);
    const steps = [];
    const locals = new Map();
    let before = block.getFirstToken(sf).end;
    let uninitialized;
    for (let index = 0; index <= statements.length; index++) {
      const st = statements[index];
      const end = st ? st.getStart(sf) : block.end - 1;
      for (const {text, line} of directives.after(before, end)) {
        const binding = /^([A-Za-z_$][\w$]*)\s*(\+=|=(?!=))/.exec(text);
        if (!binding || !locals.get(binding[1])
            || uninitialized && (binding[1] !== uninitialized || binding[2] !== '='))
          fail('local IR requires a writable local assignment in this block and must initialize any pending binding');
        const slot = scope.get(binding[1]);
        const numeric = checker.getTypeAtLocation(slot.declaration.name).flags === ts.TypeFlags.Number;
        steps.push({op: 'local_ir', source: {
          text, location: modulePath + ':' + line, ...(numeric && {numeric_destination: true}),
        }});
        if (uninitialized === binding[1]) slot.assignedByDirective = true;
        uninitialized = undefined;
      }
      if (!st) break;
      before = st.end;
      if (action && ts.isForStatement(st)) {
        const loop = countedLoop(st, scope);
        if (loop) {
          const body = ts.isBlock(st.statement) ? st.statement.statements : [st.statement];
          steps.push({op: 'bounded_loop', max_iterations: loop.bound, setup: [loop.setup], condition: loop.condition,
            update: [loop.update],
            body: sequence(st.statement, caught, caughtTypes, loop.frame, outstanding, body, returns, true, mutableRecord)});
          continue;
        }
      }
      if (ts.isVariableStatement(st) && st.declarationList.declarations.length === 1) {
        const dec = st.declarationList.declarations[0];
        const init = dec.initializer;
        const writable = Boolean(st.declarationList.flags & ts.NodeFlags.Let);
        if (action && ts.isObjectBindingPattern(dec.name) && init && ts.isObjectLiteralExpression(unwrapParens(init))
            && dec.name.elements.every(binding => ts.isIdentifier(binding.name)
              && !binding.dotDotDotToken && !binding.initializer
              && (!binding.propertyName || ts.isIdentifier(binding.propertyName) || ts.isStringLiteral(binding.propertyName)))) {
          // Acquire the entire literal before introducing any of the bindings.
          const fields = acquireLocalRecord(unwrapParens(init), scope, steps);
          for (const binding of dec.name.elements) {
            const name = binding.name.text;
            const field = fields.get((binding.propertyName ?? binding.name).text);
            if (!field || scope.has(name) || inputs.has(name))
              fail('event destructuring requires an own record field and a fresh binding: ' + name);
            steps.push({op: 'let', name, value: variable(field)});
            scope.set(name, {declaration: binding});
            locals.set(name, writable);
          }
          continue;
        }
        if (!ts.isIdentifier(dec.name)) fail('event local requires a named binding');
        const name = dec.name.text;
        if (scope.has(name) || inputs.has(name)) {
          fail('event local must have a fresh transport binding: ' + name);
        }
        locals.set(name, writable);
        if (!init) {
          if (!writable || !dec.type || uninitialized) fail('uninitialized event local needs one writable, explicitly typed binding');
          scope.set(name, {declaration: dec, assignedByDirective: false});
          uninitialized = name;
          continue;
        }
        if (action && ts.isObjectLiteralExpression(init) && !writable) {
          const recordFields = acquireLocalRecord(init, scope, steps);
          const scalarFields = init.properties.every(property => localFieldDomain(property.name));
          if (scalarFields) {
            steps.push({op: 'let', name, value: constructLocalRecord(recordFields)});
            scope.set(name, {declaration: dec, localObject: true});
          } else {
            scope.set(name, {declaration: dec, recordFields});
          }
          continue;
        }
        const initializer = unwrapParens(init);
        const wait = ts.isAwaitExpression(initializer);
        const argument = wait ? unwrapParens(initializer.expression) : initializer;
        if (!action && !wait && !writable && ts.isIdentifier(argument)) {
          const pending = scope.get(argument.text);
          if (pending?.task && pending.declaration === symbol(argument)) {
            locals.delete(name);
            scope.set(name, {declaration: dec, task: pending.task});
            continue;
          }
        }
        if (!action && wait && ts.isIdentifier(argument)) {
          const pending = scope.get(argument.text);
          if (!pending?.task || pending.declaration !== symbol(argument)) panic.unexpected("coverage blind spot: frontend/module-event.mjs:384:75");
          steps.push({op: 'task_wait', name, task: variable(pending.task)});
          scope.set(name, {declaration: dec});
          continue;
        }
        if (!action && ts.isCallExpression(argument)) {
          const port = externalCall(argument);
          if (port?.effect === 'async-barrier') {
            const args = lowerPortArguments(argument, scope);
            const task = local();
            steps.push({op: 'task_invoke', port: port.id, site: 'call_' + st.getStart(sf), args, name: task});
            if (wait) {
              steps.push({op: 'task_wait', name, task: variable(task)});
              scope.set(name, {declaration: dec});
              for (const error of port.throws) outstanding.add(error);
            } else {
              if (port.throws.length) fail('deferred external task needs an immutable nonthrowing binding');
              // Pending task handles are not writable targets for local IR.
              locals.delete(name);
              scope.set(name, {declaration: dec, task});
            }
            continue;
          }
          if (wait) {
            const call = localHelperCall(argument, scope, {asyncBody: true});
            if (!call) fail('awaited call has no bound @N external receiver');
            // This adapter's catch carrier matches declared port exception
            // classes. A local rejection can carry an arbitrary source value.
            for (let node = st; node !== fn; node = node.parent) {
              const parent = node.parent;
              if (ts.isTryStatement(parent) && parent.tryBlock === node && parent.catchClause)
                fail('local async completion in a protected catch body requires a value-aware handler');
            }
            steps.push({op: 'let', name, value: call});
            scope.set(name, {declaration: dec});
            continue;
          }
        }
        if (action && ts.isIdentifier(initializer) && unreferencedName(dec.name, sf)) {
          const declaration = symbol(initializer);
          if (declaration?.parent === sf && ts.isFunctionDeclaration(declaration) && declaration.body) {
            // Reading an already bound module function does not execute it.
            locals.delete(name);
            continue;
          }
        }
        if (action && ts.isCallExpression(initializer) && unreferencedName(dec.name, sf)) {
          const call = localHelperCall(initializer, scope, {asyncBody: true});
          if (call) {
            locals.delete(name);
            emitDetachedInvocation(call, steps);
            continue;
          }
        }
        const value = lowerValue(init, scope);
        steps.push({ op: 'let', name, value });
        const objectAlias = action && Boolean(localObjectValue(init, value, scope));
        scope.set(name, {declaration: dec, localObject: objectAlias});
        continue;
      }
      if (
        ts.isExpressionStatement(st) &&
        ts.isBinaryExpression(st.expression) &&
        [ts.SyntaxKind.EqualsToken, ts.SyntaxKind.PlusEqualsToken, ts.SyntaxKind.BarBarEqualsToken,
          ts.SyntaxKind.QuestionQuestionEqualsToken].includes(st.expression.operatorToken.kind) &&
        staticMemberName(st.expression.left) !== undefined
      ) {
        const target = [];
        let root = st.expression.left, name;
        while ((name = staticMemberName(root)) !== undefined) {
          target.unshift(name);
          root = unwrapParens(root.expression);
        }
        const {left, right, operatorToken} = st.expression;
        const operator = operatorToken.kind;
        const logical = [ts.SyntaxKind.BarBarEqualsToken, ts.SyntaxKind.QuestionQuestionEqualsToken].includes(operator);
        const assignedValue = acquiredLeft => {
          if (logical || operator === ts.SyntaxKind.EqualsToken) return lowerValue(right, scope);
          const domains = [left, right].map(value => scalarDomain(checker.getTypeAtLocation(value)));
          const [leftDomain, rightDomain] = domains;
          if (leftDomain !== rightDomain || !['number', 'text'].includes(leftDomain)) {
            fail('compound addition requires two checked numeric or text operands');
          }
          // The target path has a fixed, checked root. JS reads its old
          // value before the RHS; the following write publishes the result.
          const operands = {left: acquiredLeft ?? lowerValue(left, scope), right: lowerValue(right, scope)};
          if (leftDomain === 'text') return {op: 'value.text_concat', ...operands};
          return {op: 'exact_decimal_binary', operator: 'Add', ...operands};
        };
        if (localObject(root, scope)) {
          if (target.length !== 1 || !localFieldDomain(left)) fail('local event object write requires one checked scalar field');
          const write = {op: 'store_object_field', object: lowerValue(root, scope), field: target[0], value: assignedValue()};
          if (logical) {
            const previous = lowerValue(left, scope);
            steps.push({op: 'guarded', condition: logicalGuard(left, previous, operator), body: [write]});
          } else {
            steps.push(write);
          }
          continue;
        }
        if (ts.isIdentifier(root)) {
          const slot = scope.get(root.text);
          if (slot?.recordFields && symbol(root) === slot.declaration) {
            if (inLoop && !locals.has(root.text)) fail('loop cannot update an enclosing local record');
            if (target.length !== 1 || !slot.recordFields.has(target[0])) fail('unbound local record write');
            const previous = variable(slot.recordFields.get(target[0]));
            const value = logical
              ? {op: 'if', cond: logicalGuard(left, previous, operator), then: assignedValue(), else: previous}
              : assignedValue();
            const key = local();
            steps.push({op: 'let', name: key, value});
            slot.recordFields.set(target[0], key);
            continue;
          }
        }
        function stateWrite(receiver) {
          receiver = unwrapParens(receiver);
          if (ts.isConditionalExpression(receiver)
              && scalarDomain(checker.getTypeAtLocation(receiver.condition)) === 'bool') {
            // The branch selects the receiver before either arm reads the
            // prior value or evaluates the assignment's RHS.
            return [{op: 'branch', condition: lowerValue(receiver.condition, scope),
              yes: stateWrite(receiver.whenTrue), no: stateWrite(receiver.whenFalse)}];
          }
          if (!ts.isIdentifier(receiver) || !stateDeclarations.has(receiver.text) ||
              symbol(receiver) !== stateDeclarations.get(receiver.text)) {
            fail('write has no bound @N entryState root: ' + receiver.getText());
          }
          const path = [receiver.text, ...target];
          const previous = {op: 'source.state_value', path};
          const write = {op: 'write_state', target: path, value: assignedValue(previous)};
          if (!logical) return [write];
          const key = local(), acquired = variable(key);
          const condition = logicalGuard(left, acquired, operator);
          return [{op: 'let', name: key, value: previous}, {op: 'guarded', condition, body: [write]}];
        }
        steps.push(...stateWrite(root));
        continue;
      }
      if ((action || returns !== 'void') && ts.isReturnStatement(st)) {
        const expression = st.expression && unwrapParens(st.expression);
        if (returns === 'void' && expression && ts.isVoidExpression(expression)) {
          steps.push({op: 'discard', value: lowerValue(expression.expression, scope)}, voidReturn());
          continue;
        }
        if (returns === 'void' ? Boolean(st.expression) : !st.expression)
          fail('return does not match the checked helper signature');
        if (returns === 'ref?') {
          if (mutableRecord && localObject(expression, scope)) {
            steps.push({op: 'return', value: lowerValue(expression, scope)});
            continue;
          }
          if (!ts.isObjectLiteralExpression(expression)) fail('event record result needs a local literal allocation');
          const fields = acquireLocalRecord(expression, scope, steps);
          const value = mutableRecord ? constructLocalRecord(fields) : {
            op: 'value.data_record',
            parts: Array.from(fields, ([name, slot]) => ({kind: 'field', name, value: variable(slot)})),
          };
          steps.push({op: 'return', value});
          continue;
        }
        steps.push(st.expression ? {op: 'return', value: lowerValue(st.expression, scope)} : voidReturn());
        continue;
      }
      if (!action && returns !== 'void' && ts.isIfStatement(st)
          && checker.getTypeAtLocation(st.expression).flags & ts.TypeFlags.BooleanLike) {
        function arm(statement) {
          if (!statement) return [];
          const body = ts.isBlock(statement) ? statement.statements : [statement];
          return sequence(statement, caught, caughtTypes, scope, outstanding, body, returns, false, mutableRecord);
        }
        steps.push({op: 'branch', condition: lowerValue(st.expression, scope),
          yes: arm(st.thenStatement), no: arm(st.elseStatement)});
        continue;
      }
      const throwsLiteral = statement => ts.isThrowStatement(statement) && ts.isStringLiteral(unwrapParens(statement.expression));
      const literalThrow = statement => ({op: 'throw_value', value: lowerValue(statement.expression, scope)});
      if (action && throwsLiteral(st)) {
        steps.push(literalThrow(st));
        continue;
      }
      if (action && ts.isIfStatement(st) && !st.elseStatement && throwsLiteral(st.thenStatement)
          && checker.getTypeAtLocation(st.expression).flags & ts.TypeFlags.BooleanLike) {
        steps.push({op: 'branch', condition: lowerValue(st.expression, scope), yes: [literalThrow(st.thenStatement)], no: []});
        continue;
      }
      if (action && ts.isIfStatement(st) && !st.elseStatement
          && ts.isReturnStatement(st.thenStatement) && !st.thenStatement.expression
          && checker.getTypeAtLocation(st.expression).flags & ts.TypeFlags.BooleanLike) {
        if (inLoop) {
          steps.push({op: 'branch', condition: lowerValue(st.expression, scope), yes: [voidReturn()], no: []});
          continue;
        }
        const condition = {op: 'not', value: lowerValue(st.expression, scope)};
        // The opposite arm reaches the end of this void function. Keep the
        // following statements in the admitted branch without moving effects.
        const suffix = sequence(block, caught, caughtTypes, scope, outstanding, statements.slice(index + 1), returns);
        steps.push({op: 'guarded', condition, body: suffix});
        break;
      }
      if (action && ts.isExpressionStatement(st)) {
        const expr = unwrapParens(st.expression);
        if (ts.isAwaitExpression(expr) && index === statements.length - 1 && returns === 'void') {
          const operand = unwrapParens(expr.expression);
          if (ts.isCallExpression(operand)) {
            const discard = Boolean(checker.getTypeAtLocation(operand).flags & ts.TypeFlags.Void);
            const value = localHelperCall(operand, scope, {discard});
            if (value) {
              // Acquire and execute the known non-Promise operand. There is
              // no business continuation after this body's final await.
              steps.push({op: 'discard', value});
              continue;
            }
          }
        }
        const detached = ts.isVoidExpression(expr);
        const call = detached ? unwrapParens(expr.expression) : expr;
        if (ts.isCallExpression(call) && !call.questionDotToken
            && !call.arguments.some(ts.isSpreadElement)) {
          const port = externalCall(call);
          if (port && !detached && port.effect === 'sync' && !port.params.length && !port.throws.length) {
            steps.push({op: 'call_sync', port: port.id, target: port.endpoint, site: 'sync_' + st.getStart(sf)});
            continue;
          }
          const unavailable = unavailableSourceCall(call, scope);
          if (unavailable) {
            steps.push({op: 'discard', value: unavailable});
            continue;
          }
          const lowered = !detached && localHelperCall(call, scope, {discard: true});
          if (lowered) {
            steps.push({op: 'invoke_discard', call: lowered});
            continue;
          }
          const target = unwrapParens(call.expression);
          expectCondition(ts.isIdentifier(target), 'unexpected helper call target');
          const helper = symbol(target);
          if (helper && ts.isFunctionDeclaration(helper) && helper.getSourceFile() === sf && helper.body
              && !helper.typeParameters?.length && !helper.asteriskToken && !active.has(helper)) {
            const asynchronous = helper.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword);
            const params = closedFormals(helper.parameters, 'local helper', checker);
            if (params.length !== call.arguments.length) fail('local helper argument count does not match');
            if (asynchronous && detached && helper.body.statements.length === 1 && !params.length) {
              const first = helper.body.statements[0];
              const awaited = ts.isExpressionStatement(first) && ts.isAwaitExpression(first.expression)
                ? unwrapParens(first.expression.expression) : undefined;
              const target = awaited && externalCall(awaited);
              if (target?.effect === 'async-barrier' && target.returns === 'void' && !target.throws.length) {
                promiseValue(helper.type, ts.SyntaxKind.VoidKeyword);
                steps.push({op: 'start_detached', port: target.id, site: 'detached_' + st.getStart(sf),
                  args: lowerPortArguments(awaited, new Map())});
                continue;
              }
            }
          }
          const background = localHelperCall(call, scope, {asyncBody: true});
          if (background) {
            emitDetachedInvocation(background, steps);
            continue;
          }
        }
      }
      if (!action && ts.isTryStatement(st) && st.catchClause && !st.finallyBlock) {
        const raised = new Set();
        const body = sequence(st.tryBlock, caught, caughtTypes, scope, raised);
        const classes = [...raised].sort();
        const name = st.catchClause.variableDeclaration?.name.getText();
        const escapes = new Set();
        const handler = sequence(st.catchClause.block, name, classes, scope, escapes);
        if (classes.length) for (const error of escapes) outstanding.add(error);
        steps.push({ op: 'catch', classes, body, handler });
        continue;
      }
      if (
        ts.isThrowStatement(st) &&
        caught &&
        ts.isIdentifier(st.expression) &&
        st.expression.text === caught
      ) {
        for (const type of caughtTypes) outstanding.add(type);
        steps.push({ op: 'rethrow' });
        continue;
      }
      fail('unlowered event statement: ' + ts.SyntaxKind[st.kind]);
    }
    return steps;
  }
  // The typed entry signature binds each P input once. Local relation
  // directives can use those lexical names without rebinding the inputs.
  const steps = sequence(fn.body);
  directives.requireConsumed();
  // TypeScript does not execute relation comments. Only definite reads of
  // their same bound declaration after a recognized assignment in its
  // actual lexical scope may bypass this one TS diagnostic. All other
  // failures, including those on unreachable source branches, still reject.
  assertTypeScript(sf, checker, errors.filter(d => d.code !== 2454 || d.file !== sf || !typedIRReads.has(d.start)), fail);
  if (result === 'void' && steps.at(-1)?.op !== 'return') steps.push(voidReturn());
  let environment = states;
  if (synchronous) {
    environment = Object.create(null);
    const retain = target => {
      const [root, ...path] = target;
      const declared = states[root];
      let field = declared.fields;
      for (const name of path.slice(0, -1)) field = field[name];
      retainStateField(environment, root, path, declared.source, field[path.at(-1)]);
    };
    const retainAccesses = node => {
      if (!node || typeof node !== 'object') return;
      if (node.op === 'write_state') retain(node.target);
      if (node.op === 'source.state_value') retain(node.path);
      for (const item of Object.values(node)) retainAccesses(item);
    };
    retainAccesses(steps);
    for (const helper of helpers.values()) retainAccesses(helper.steps);
  }
  return {
    function: modulePath + '#' + entryName,
    excerpt: sf.text.slice(fn.getStart(sf), fn.body.getStart(sf)).trimEnd(),
    types,
    environment,
    parameters,
    borrowedInputs,
    openReferences: [...openReceivers.keys()].map(parameter => parameter.name.text),
    returns: result,
    helpers,
    synchronous,
    ports,
    steps,
  };
}
