// Lower an observed module entry in source order. An await binds the
// completion of the request it waits for. Inputs bind to actual formals.
import ts from 'typescript';
import { expectCondition, panic } from '../diagnostics/internal.mjs';
import { closedErrorDeclaration, normalizerMarkers, rejectionNames, retainStateField, singleAnnotatedBinding, stateBinding } from './module-projection.mjs';
import { definedModuleExport, directThrowLiteral, exactDecimalToken, exactIntegerLiteral, expandLiteralArguments, isLocalExportList, isNullableTextType, parseSourceModule, plainRecordFieldName, staticMemberName, textWireValue, unreferencedName, unwrapParens } from './source-syntax.mjs';
import { localDirectives } from './local-directives.mjs';
import { assertTypeScript, callableInput, typeScriptProgram } from './typed-module.mjs';
import { hasLocalDirectiveNamespace, isOfficialNamespaceImport, lowerRoundScale, standardCalls } from './standard-library.mjs';

function fail(message) {
  throw new Error(`SCENARIO_MODULE_INPUT: ${message}`);
}

const parameterAliases = new Map([['boolean', 'bool'], ['string', 'text']]);
export const eventScalarTypes = {bool: 'bool', text: 'text?', 'text?': 'text?', number: 'decimal', void: 'unit'};
function hostType(node, checker, binding) {
  if (!node) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:18:14"); }
  const declared = checker.getTypeAtLocation(node);
  if (isNullableTextType(declared)) return 'text?';
  const completion = checker.getAwaitedType(declared);
  if (completion && completion !== declared) {
    const type = node.getText();
    if (binding) fail(`event input field ${binding} requires a delivered value, not ${type}`);
    fail(`await requires a bound external task to supply the completion value of ${type}`);
  }
  const written = ts.isTypeOperatorNode(node) && node.operator === ts.SyntaxKind.ReadonlyKeyword ? node.type : node;
  if (ts.isArrayTypeNode(written)) return hostType(written.elementType, checker, binding) + '[]';
  const type = node.getText();
  if (!/^[A-Za-z_$][\w$]*$/.test(type)) panic.unexpected("[盲点暴力改写] JSB module-event:27:41:27:81");
  return parameterAliases.get(type) ?? type;
}

function closedFormals(formals, role, domain, optionalInputs = false) {
  return formals.filter(p => !(ts.isIdentifier(p.name) && p.name.text === 'this')).map((p, index) => {
    if (!ts.isIdentifier(p.name) || p.dotDotDotToken || !optionalInputs && p.questionToken || p.initializer) { panic.unexpected("[盲点暴力改写] JSB module-event:33:110:35:6"); }
    return {name: p.name.text, type: domain(p, index), declaration: p};
  });
}

export function readModuleEvent(modulePath, text, entryName, physicalPath = modulePath, options = {}) {
  const sf = options.parsed ?? parseSourceModule(physicalPath, text, modulePath);
  const {checker, errors} = typeScriptProgram(physicalPath, sf, fail, {
    allowOfficial: sf.statements.some(isOfficialNamespaceImport),
    exactOptionalPropertyTypes: options.exactOptionalPropertyTypes,
    sourceLabel: modulePath,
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
  function inputInterfaceName(declared) {
    const declaration = declared.getSymbol()?.declarations?.[0];
    return declaration?.getSourceFile() === sf && ts.isInterfaceDeclaration(declaration)
      && !(declaration.typeParameters == null ? undefined : panic.unexpected("[盲点暴力改写] JSB module-event:67:remaining")) ? declaration.name.text : undefined;
  }
  function isNamedDataField(declaration) {
    return ts.isPropertySignature(declaration) && plainRecordFieldName(declaration.name) !== undefined;
  }
  function registerInputInterface(declared, name) {
    if (Object.hasOwn(types, name)) return;
    const members = checker.getPropertiesOfType(declared);
    if (!members.length || checker.getIndexInfosOfType(declared).length
        || declared.getCallSignatures().length || declared.getConstructSignatures().length)
      fail(`${modulePath}#${entryName}: entry interface requires closed data fields (${name})`);
    const fields = Object.create(null);
    // Register the declaration before its field edges, so recursive types
    // stay nominal instead of being eagerly expanded into infinite records.
    const optional_fields = [];
    types[name] = {fields, optional_fields};
    for (const member of members) {
      if (!member.declarations?.every(isNamedDataField))
        fail(`${modulePath}#${entryName}: entry interface requires named, required data fields (${name}.${member.name})`);
      const value = checker.getTypeOfSymbolAtLocation(member, member.declarations[0]);
      if (member.flags & ts.SymbolFlags.Optional) {
        const defined = definedScalarDomain(value);
        const domain = defined ? defined + ' | undefined' : scalarDomain(value);
        if (!domain) fail(`${modulePath}#${entryName}: unsupported optional entry interface field ${name}.${member.name}`);
        optional_fields.push(member.name);
        fields[member.name] = domain;
        continue;
      }
      const scalar = isNullableTextType(value) ? 'text?' : scalarDomain(value);
      if (scalar) {
        fields[member.name] = scalar;
        continue;
      }
      const present = checker.getNonNullableType(value);
      const nested = inputInterfaceName(present);
      if (!nested || (present !== value && !value.types?.every(
        part => part === present || part.flags === ts.TypeFlags.Null)))
        fail(`${modulePath}#${entryName}: unsupported entry interface field ${member.name} (${name}: ${checker.typeToString(value)})`);
      registerInputInterface(present, nested);
      fields[member.name] = nested + (present !== value ? '?' : '');
    }
  }
  function resolvedPortDomain(type) {
    const seen = new Set();
    let dimensions = '';
    while (type && !seen.has(type)) {
      const domain = isNullableTextType(type) ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:70:49")
        : type.flags & ts.TypeFlags.Void ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:71:44") : scalarDomain(type) ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:71:75");
      if (domain) return domain + dimensions;
      panic.unexpected("coverage blind spot: eb29e503a:tools/frontend/module-event.mjs:73:39");
    }
    panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:78:5");
  }
  function portDomain(written, resolved) {
    return written && checker.getTypeAtLocation(written) === resolved
      ? hostType(written, checker)
      : resolvedPortDomain(resolved);
  }
  function definedScalarDomain(type) {
    if (!type.isUnion() || !type.types.some(member => member.flags === ts.TypeFlags.Undefined))
      return;
    const present = type.types.filter(member => !(member.flags & ts.TypeFlags.Undefined));
    for (const [flag, domain] of [[ts.TypeFlags.StringLike, 'text'],
      [ts.TypeFlags.BooleanLike, 'bool'], [ts.TypeFlags.NumberLike, 'number']]) {
      if (present.length && present.every(member => (member.flags & flag) !== 0)) return domain;
    }
  }
  function builtinEntryDomain(type) {
    const seen = new Set();
    let dimensions = '';
    while (type && !seen.has(type)) {
      if (type.flags === ts.TypeFlags.Number) return 'number' + dimensions;
      if (type.flags === ts.TypeFlags.String) return 'text' + dimensions;
      if (type === checker.getBooleanType()) return 'bool' + dimensions;
      if (!checker.isArrayType(type)) return;
      seen.add(type);
      [type] = checker.getTypeArguments(type);
      dimensions += '[]';
    }
  }
  function entryDomain(parameter) {
    const declared = parameter.type && checker.getTypeAtLocation(parameter.type);
    if (parameter.questionToken) {
      const present = definedScalarDomain(checker.getTypeAtLocation(parameter.name));
      if (!present) fail(`${modulePath}#${entryName}: unsupported optional entry parameter ${parameter.name.getText()} (${checker.typeToString(declared)})`);
      return present + ' | undefined';
    }
    if (declared && checker.getPromisedTypeOfPromise(declared)) {
      fail(`${modulePath}#${entryName}: entry parameter ${parameter.name.getText()} cannot accept a Promise (${parameter.type.getText()})`);
    }
    if (synchronous && callableInput(parameter, checker, type => isNullableTextType(type) ? 'text?' : scalarDomain(type))) {
      openReceivers.set(parameter, declared?.aliasSymbol);
      return 'unknown';
    }
    const nullableRecord = declared?.isUnion() && declared.types.length === 2
      && declared.types.some(member => member.flags === ts.TypeFlags.Null);
    const present = nullableRecord ? checker.getNonNullableType(declared) : declared;
    const nominal = present && inputInterfaceName(present);
    if (nominal) {
      registerInputInterface(present, nominal);
      borrowedInterfaceInputs.add(parameter);
      return nominal + (nullableRecord ? '?' : '');
    }
    if (nullableRecord) {
      const name = sourceRecord(present);
      if (name) return name + '?';
    }
    if (declared?.isIntersection() && ts.isIntersectionTypeNode(parameter.type)
        && declared.types.every(type => type.flags & ts.TypeFlags.Object
          && type.objectFlags & ts.ObjectFlags.Anonymous)) {
      const fields = Object.create(null), optional_fields = [];
      const members = checker.getPropertiesOfType(declared);
      if (!members.length || checker.getIndexInfosOfType(declared).length
          || declared.getCallSignatures().length || declared.getConstructSignatures().length)
        fail('anonymous record input requires closed declared fields');
      for (const member of members) {
        if (!member.declarations?.every(isNamedDataField))
          fail('anonymous record input requires named data fields');
        const type = checker.getTypeOfSymbolAtLocation(member, parameter.type);
        const defined = definedScalarDomain(type);
        const domain = defined ? defined + ' | undefined' : scalarDomain(type);
        if (!domain) fail(`unsupported anonymous record field ${member.name}`);
        fields[member.name] = domain;
        if (member.flags & ts.SymbolFlags.Optional) optional_fields.push(member.name);
      }
      // This identity is only a carrier lookup key, not a source/PERS type.
      const binding = `@anonymous:${parameter.name.text}`;
      types[binding] = {fields, optional_fields};
      anonymousParameters.add(parameter);
      return binding;
    }
    return builtinEntryDomain(declared) ?? hostType(parameter.type, checker);
  }
  const lowerOfficial = standardCalls(checker, fail);
  const types = Object.create(null), states = Object.create(null), parameters = Object.create(null);
  const typedIRReads = new Set();
  const inputs = new Map(), externalReceivers = new Map(), stateDeclarations = new Map();
  const ports = [];
  const openReceivers = new Map(), anonymousParameters = new Set(), borrowedInterfaceInputs = new Set();
  const fn = definedModuleExport(sf, entryName, fail);
  const async = fn.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword);
  // A local directive can prove definite assignment later in this pass.
  // It cannot make another source type or syntax error valid.
  const earlyErrors = errors.filter(d => d.code !== 2454);
  if (earlyErrors.length) assertTypeScript(sf, checker, earlyErrors);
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
  // The entry is a valid invocation shape; check resolved types before
  // lowering its event steps, including declarations that will never be read.
  assertTypeScript(sf, checker, []);
  function promiseValue(type, allowed = undefined) {
    if (!type || !ts.isTypeReferenceNode(type) || type.typeName.getText() !== 'Promise' ||
        type.typeArguments?.length !== 1 ||
        !checker.getSymbolAtLocation(type.typeName)?.declarations?.some(d => d.getSourceFile().isDeclarationFile) ||
        (allowed && type.typeArguments[0].kind !== allowed)) {
      fail('awaited external port requires a closed Promise<Element>');
    }
    return type.typeArguments[0];
  }
  function registerPort(contract, signature, specialized = false) {
    const {method, root, synchronousPort, writtenResult, throws, receiver} = contract;
    const domain = (written, type) => {
      if (!specialized || written && checker.getTypeAtLocation(written) === type)
        return portDomain(written, type);
      const known = type && (scalarDomain(type) ?? builtinEntryDomain(type));
      if (known) return known;
      if (type && isNullableTextType(type)) return 'text?';
      if (type?.flags === ts.TypeFlags.Void) return 'void';
      // Reuse the admitted nominal layout only when substitution resolves
      // to that exact declaration, not to a shape or a generic instantiation.
      const nominal = type && sourceRecord(type);
      if (nominal && Object.hasOwn(types, nominal)
          && checker.getDeclaredTypeOfSymbol(type.aliasSymbol) === type) return nominal;
      fail(`${modulePath}#${method.name.text}: unsupported concrete external port type ${type ? checker.typeToString(type) : '(unresolved)'}`);
    };
    const resultType = checker.getReturnTypeOfSignature(signature);
    const returns = synchronousPort ? 'void'
      : domain(writtenResult, checker.getAwaitedType(resultType));
    const params = closedFormals(method.parameters, 'external port', (parameter, index) =>
      domain(parameter.type, checker.getTypeOfSymbolAtLocation(signature.parameters[index], receiver.name)));
    const port = {
      id: 'port_' + ports.length, endpoint: modulePath + '#' + root + '.' + method.name.text,
      excerpt: method.getText(sf), params: params.map(({name, type}) => ({name, type})),
      returns, effect: synchronousPort ? 'sync' : 'async-barrier', throws,
    };
    ports.push(port);
    return port;
  }
  const result = synchronous ? 'void'
    : hostType(promiseValue(fn.type, options.valueResult ? undefined : ts.SyntaxKind.VoidKeyword), checker);
  for (const [position, p] of closedFormals(fn.parameters, modulePath + '#' + entryName, entryDomain, true).entries()) {
    parameters[p.name] = {position, type: p.type,
      ...(anonymousParameters.has(p.declaration) && {inline_record: true})};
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
            Object.hasOwn(fields, field.name.text)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:144:53"); }
        if (!field.type) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:145:26"); }
        fields[field.name.text] = hostType(field.type, checker, `${st.name.text}.${field.name.text}`);
      }
      types[st.name.text] = {fields};
    }
    if (!marks.size) {
      if (ts.isFunctionDeclaration(st) || ts.isTypeAliasDeclaration(st) || ts.isInterfaceDeclaration(st)
          || isLocalExportList(st) || isOfficialNamespaceImport(st)
          || closedErrorDeclaration(st, checker, sf)) continue;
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
        !ts.isTypeReferenceNode(declaration.type) || declaration.initializer) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:173:79"); }
    const declarations = checker.getSymbolAtLocation(declaration.type.typeName)?.declarations;
    const iface = declarations?.length === 1 && declarations[0];
    if (!iface || iface.getSourceFile() !== sf || !ts.isInterfaceDeclaration(iface)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:178:86"); }
    const receiverType = checker.getTypeAtLocation(declaration.type);
    if (receiverType.getCallSignatures().length || receiverType.getConstructSignatures().length
        || checker.getIndexInfosOfType(receiverType).length) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:183:62"); }
    const methods = new Map();
    externalReceivers.set(declaration, methods);
    for (const member of checker.getPropertiesOfType(receiverType)) {
      const signatures = checker.getTypeOfSymbolAtLocation(member, declaration.name).getCallSignatures();
      if (!signatures.length) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:190:31"); }
      for (const signature of signatures) {
        const method = signature.getDeclaration();
        if (!method || method.getSourceFile() !== sf || !ts.isMethodSignature(method)
            || !ts.isIdentifier(method.name) || method.questionToken) {
          fail('@N external interface requires named, required methods');
        }
        const synchronousPort = method.type?.kind === ts.SyntaxKind.VoidKeyword;
        const contract = {
          method, root, synchronousPort, receiver: declaration,
          writtenResult: synchronousPort ? undefined : promiseValue(method.type),
          throws: rejectionNames(method, checker, sf, detail =>
            fail(`${modulePath}#${method.name.text}: ${detail}`)),
        };
        // A generic declaration carries no concrete argument or receipt domain
        // until TypeScript has selected and instantiated it at a call.
        methods.set(method, method.typeParameters?.length
          ? {...contract, specializations: new Map()}
          : registerPort(contract, signature));
      }
    }
  }
  function scalarRecord(type) {
    return Object.hasOwn(types, type) && !types[type].optional_fields?.length
      && Object.values(types[type].fields).every(domain => Object.hasOwn(eventScalarTypes, domain) && domain !== 'void');
  }
  const nestedState = Object.values(states).some(state => Object.values(state.fields).some(field => typeof field === 'object'));
  const borrowedInputs = new Set(Object.entries(parameters).filter(([name, {type}]) =>
    borrowedInterfaceInputs.has(inputs.get(name)) || synchronous && nestedState && scalarRecord(type))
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
  function objectFieldValue(object, field, type) {
    const nominal = inputInterfaceName(checker.getNonNullableType(type));
    const returns = nominal && Object.hasOwn(types, nominal) ? 'ref?'
      : isNullableTextType(type) ? 'text?' : eventScalarTypes[scalarDomain(type)];
    if (!returns) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:312:23"); }
    return {op: 'object_field', object, field, returns};
  }
  function localObject(node, scope) {
    node = unwrapParens(node);
    if (!ts.isIdentifier(node)) return;
    const declaration = symbol(node);
    if (borrowedInputs.has(node.text) && declaration === inputs.get(node.text)) return true;
    const slot = scope.get(node.text);
    return slot?.localObject && declaration === slot.declaration;
  }
  function localFieldDomain(node) {
    const type = checker.getTypeAtLocation(node);
    return scalarDomain(type) ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:247:34");
  }
  function stateRecordValue(value) {
    if (value.op !== 'source.state_value') return false;
    return panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:251:29");
  }
  function localObjectValue(node, value, scope) {
    if (localObject(node, scope) || stateRecordValue(value)) return true;
    if (value.op === 'invoke') return helpers.get(value.function)?.localObject;
    if (value.op === 'object_field') return value.returns === 'ref?';
    const expression = unwrapParens(node);
    return value.op === 'if' && ts.isConditionalExpression(expression)
      && localObjectValue(expression.whenTrue, value.then, scope)
      && localObjectValue(expression.whenFalse, value.else, scope);
  }
  const nativeUndefined = checker.resolveName('undefined', undefined, ts.SymbolFlags.Value, false);
  const sourceUndefined = expression => {
    const value = unwrapParens(expression);
    return ts.isIdentifier(value) && value.text === 'undefined'
      && nativeUndefined !== undefined && checker.getSymbolAtLocation(value) === nativeUndefined;
  };
  function anonymousInputField(receiver, key) {
    if (!ts.isIdentifier(receiver)) return;
    const parameter = inputs.get(receiver.text);
    if (!anonymousParameters.has(parameter) || symbol(receiver) !== parameter) return;
    const shape = types[parameters[receiver.text].type];
    if (!Object.hasOwn(shape.fields, key)) panic.unexpected("[盲点暴力改写] JSB module-event:370:44:370:51");
    const value = variable(receiver.text);
    return {
      domain: shape.fields[key],
      optional: shape.optional_fields.includes(key),
      read: {op: 'value.field', value, name: key},
      present: {op: 'value.has_data_field', value,
        key: {op: 'const', type: 'text?', value: textWireValue(key)}},
    };
  }
  function sourceDataField(receiver, key, scope) {
    const input = anonymousInputField(receiver, key);
    if (input) return input;
    if (localObject(receiver, scope)) {
      const nominal = inputInterfaceName(checker.getTypeAtLocation(receiver));
      const shape = types[nominal];
      if (shape?.optional_fields?.includes(key)) {
        const value = lowerValue(receiver, scope);
        return {
          domain: shape.fields[key], optional: true, borrowed: true,
          read: {op: 'value.field', value, name: key},
          present: {op: 'value.has_data_field', value,
            key: {op: 'const', type: 'text?', value: textWireValue(key)}},
        };
      }
    }
    const fields = [key];
    let root = receiver, member;
    while ((member = staticMemberName(root)) !== undefined) {
      fields.unshift(member);
      root = unwrapParens(root.expression);
    }
    if (!ts.isIdentifier(root) || symbol(root) !== stateDeclarations.get(root.text)) return;
    let contract = states[root.text]?.fields;
    for (const field of fields) contract = contract?.[field];
    if (contract?.optional !== true) return;
    const path = [root.text, ...fields];
    return {domain: contract.type, optional: true,
      read: {op: 'source.state_value', path}, present: {op: 'source.state_has_field', path}};
  }
  const undefinedSuffix = ' | undefined';
  // The only callback available in a value expression reads invariant P.
  // State, port and task effects are emitted by sequence at their own site.
  function lowerValue(n, scope) {
    n = unwrapParens(n);
    if (ts.isIdentifier(n)) {
      const declaration = symbol(n);
      if (inputs.get(n.text) === declaration && declaration) {
        const value = variable(n.text);
        const defined = scalarDomain(checker.getTypeAtLocation(n));
        if (defined && parameters[n.text].type === defined + ' | undefined') {
          return {op: 'narrow_defined', value, returns: eventScalarTypes[defined]};
        }
        return value;
      }
      const slot = scope.get(n.text);
      if (!slot || declaration !== slot.declaration) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:271:54"); }
      if (slot.task) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:272:22"); }
      if (slot.recordFields) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:273:30"); }
      if (slot.assignedByDirective) typedIRReads.add(n.getStart(sf));
      const value = variable(slot.transport ?? n.text);
      if (slot.optionalScalar && scalarDomain(checker.getTypeAtLocation(n)) === slot.optionalScalar) {
        return {op: 'narrow_defined', value, returns: eventScalarTypes[slot.optionalScalar]};
      }
      return value;
    }
    if (inActionScope() && ts.isCallExpression(n)) {
      const official = lowerOfficial(n, arg => lowerValue(arg, scope));
      if (official?.name === 'currentTimeMillis' && !official.args.length)
        return {op: 'widen_integer', value: {op: 'source.clock'}};
      if (official?.name === 'trim') return {op: 'value.text_trim', value: official.args[0]};
      if (official?.name === 'multiply') return {op: 'exact_decimal_binary', operator: 'Mul',
        left: official.args[0], right: official.args[1]};
      if (official?.name === 'round') return {op: 'decimal_round', value: official.args[0],
        scale: lowerRoundScale(official.scale, condition => condition), mode: official.mode};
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
      { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:307:7"); }
    const member = staticMemberName(n);
    if (member !== undefined) {
      const field = sourceDataField(unwrapParens(n.expression), member, scope);
      if (field?.optional) {
        const permitsUndefined = field.domain.endsWith(undefinedSuffix);
        const domain = permitsUndefined ? field.domain.slice(0, -undefinedSuffix.length) : field.domain;
        const returns = eventScalarTypes[domain];
        const union = `union<${returns}|undefined>`;
        const widened = value => ({op: 'widen_union', value, returns: union});
        const value = {op: 'if', cond: field.present,
          then: permitsUndefined ? field.read : widened(field.read),
          else: widened({op: 'value.undefined'})};
        return scalarDomain(checker.getTypeAtLocation(n)) === domain
          ? {op: 'narrow_defined', value, returns} : value;
      }
      if (field?.domain.endsWith(undefinedSuffix))
        panic.unexpected("[盲点暴力改写] JSB module-event:444:110:444:122");
      const objectField = object => objectFieldValue(object, member, checker.getTypeAtLocation(n));
      if (localObject(n.expression, scope)) return objectField(lowerValue(n.expression, scope));
      const fields = [];
      let root = n, name;
      while ((name = staticMemberName(root)) !== undefined) {
        fields.unshift(name);
        root = unwrapParens(root.expression);
      }
      if (ts.isIdentifier(root)) {
        const slot = scope.get(root.text);
        if (slot?.recordFields) {
          panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:324:35");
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
      if (operator === ts.SyntaxKind.InKeyword) {
        const key = unwrapParens(n.left);
        const field = ts.isStringLiteral(key) && sourceDataField(unwrapParens(n.right), key.text, scope);
        if (field) return field.present;
      }
      if (operator === ts.SyntaxKind.QuestionQuestionToken) {
        const selected = unwrapParens(n.left);
        if ((ts.isPropertyAccessExpression(selected) || ts.isElementAccessExpression(selected)) && selected.questionDotToken) {
          const source = unwrapParens(selected.expression);
          const index = ts.isElementAccessExpression(selected) && unwrapParens(selected.argumentExpression);
          let key = ts.isPropertyAccessExpression(selected) ? selected.name.text
            : index && ts.isStringLiteral(index) ? index.text : undefined;
          if (key === undefined && index && ts.isIdentifier(index)) {
            const declaration = symbol(index);
            const acquired = scope.get(index.text);
            if (declaration && acquired?.declaration === declaration
                && ts.isVariableDeclaration(declaration) && (declaration.parent.flags & ts.NodeFlags.Const)
                && declaration.initializer) {
              const literal = unwrapParens(declaration.initializer);
              if (ts.isStringLiteral(literal)) key = literal.text;
            }
          }
          const owner = checker.getNonNullableType(checker.getTypeAtLocation(source));
          const field = key !== undefined && checker.getPropertyOfType(owner, key);
          const record = types[sourceRecord(owner) ?? inputInterfaceName(owner)];
          if (!ts.isIdentifier(source) || !record || !field || !Object.hasOwn(record.fields, key)
              || !scalarDomain(checker.getTypeAtLocation(n))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:355:63"); }
          // A frame slot already holds the receiver. The missing branch never
          // reads its member, and the selected fallback is acquired once.
          const receiver = lowerValue(source, scope);
          const cond = {op: 'reference_present', value: receiver};
          const fieldType = checker.getTypeOfSymbolAtLocation(field, selected);
          const member = localObject(source, scope)
            ? objectFieldValue(receiver, key, fieldType)
            : {op: 'value.field', value: receiver, name: key};
          const fallback = lowerValue(n.right, scope);
          const then = isNullableTextType(fieldType)
            ? {op: 'value.text_null_fallback', value: member, fallback} : member;
          return {op: 'if', cond, then, else: fallback};
        }
        // A scalar with undefined as its only missing value keeps the
        // present input untouched, including zero and empty text.
        const key = staticMemberName(selected);
        const field = key !== undefined && sourceDataField(unwrapParens(selected.expression), key, scope);
        const type = checker.getTypeAtLocation(selected);
        const domain = definedScalarDomain(type) ?? (field?.borrowed && scalarDomain(type));
        if (domain && field && [domain, domain + undefinedSuffix].includes(field.domain)
            && scalarDomain(checker.getTypeAtLocation(n.right)) === domain) {
          const fallback = lowerValue(n.right, scope);
          let defined = field.read;
          if (field.domain !== domain) {
            const read = value => ({op: 'if', cond: {op: 'value.is_undefined', value},
              then: fallback, else: {op: 'narrow_defined', value, returns: eventScalarTypes[domain]}});
            if (field.borrowed) {
              const name = local();
              defined = {op: 'value.let', name, initializer: field.read,
                body: read(variable(name)), returns: eventScalarTypes[domain]};
            } else {
              defined = read(field.read);
            }
          }
          return field.optional ? {op: 'if', cond: field.present, then: defined, else: fallback} : defined;
        }
        if (domain && scalarDomain(checker.getTypeAtLocation(n.right)) === domain && ts.isIdentifier(selected)) {
          const value = lowerValue(selected, scope);
          const cond = {op: 'value.is_undefined', value};
          return {op: 'if', cond, then: lowerValue(n.right, scope),
            else: {op: 'narrow_defined', value, returns: eventScalarTypes[domain]}};
        }
      }
      const compare = [ts.SyntaxKind.EqualsEqualsEqualsToken, ts.SyntaxKind.ExclamationEqualsEqualsToken].includes(operator);
      const checked = (node, flag) => {
        const type = checker.getTypeAtLocation(node);
        return (type.isUnion() ? type.types : [type]).every(part => part.flags & flag);
      };
      const pairIn = flags => [n.left, n.right].every(child => checked(child, flags));
      const textOrNull = ts.TypeFlags.StringLike | ts.TypeFlags.Null;
      if (compare) {
        const [left, right] = [n.left, n.right].map(unwrapParens);
        const borrowedEntryType = operand => {
          if (!ts.isIdentifier(operand)) return;
          const formal = inputs.get(operand.text);
          if (!borrowedInterfaceInputs.has(formal) || symbol(operand) !== formal) return;
          const domain = parameters[operand.text].type;
          if (!domain.endsWith('?')) return domain;
        };
        const leftBorrowed = borrowedEntryType(left);
        if (leftBorrowed && leftBorrowed === borrowedEntryType(right)) {
          return {op: 'local_reference_equal', left: lowerValue(left, scope), right: lowerValue(right, scope),
            different: operator === ts.SyntaxKind.ExclamationEqualsEqualsToken};
        }
        const possiblyUndefined = sourceUndefined(left) ? right
          : sourceUndefined(right) ? left : undefined;
        const key = possiblyUndefined && staticMemberName(possiblyUndefined);
        const field = key !== undefined && sourceDataField(unwrapParens(possiblyUndefined.expression), key, scope);
        const exact = field?.optional && !field.domain.endsWith(undefinedSuffix);
        if (possiblyUndefined && (exact || definedScalarDomain(checker.getTypeAtLocation(possiblyUndefined)))) {
          const absent = exact ? {op: 'not', value: field.present}
            : {op: 'value.is_undefined', value: lowerValue(possiblyUndefined, scope)};
          return operator === ts.SyntaxKind.ExclamationEqualsEqualsToken
            ? {op: 'not', value: absent} : absent;
        }
        const candidate = left.kind === ts.SyntaxKind.NullKeyword ? right
          : right.kind === ts.SyntaxKind.NullKeyword ? left : undefined;
        if (candidate) {
          const type = checker.getTypeAtLocation(candidate);
          const present = checker.getNonNullableType(type);
          const name = sourceRecord(present) ?? inputInterfaceName(present);
          if (name && Object.hasOwn(types, name) && (type === present
              || type.isUnion() && type.types.every(part => part === present || part.flags === ts.TypeFlags.Null))) {
            const isPresent = {op: 'reference_present', value: lowerValue(candidate, scope)};
            return operator === ts.SyntaxKind.ExclamationEqualsEqualsToken
              ? isPresent : {op: 'not', value: isPresent};
          }
        }
      }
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
    panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:410:5");
  }
  const directives = localDirectives(sf, fn.body);
  const active = new Set([fn]);
  // Helpers have their own action body even when the selected entry settles.
  const inActionScope = () => synchronous || active.size > 1;
  const helperKeys = new Map(), helpers = new Map();
  let nextHelper = 0;
  const voidReturn = () => ({op: 'return', value: {op: 'const', type: 'unit', value: null}});
  function externalCall(call) {
    if (!ts.isCallExpression(call)) return;
    const callee = unwrapParens(call.expression);
    if (!ts.isPropertyAccessExpression(callee) || callee.questionDotToken || !ts.isIdentifier(callee.expression)) return;
    // The bound port has a required method, so optional invocation still calls it.
    const methods = externalReceivers.get(symbol(callee.expression));
    const signature = checker.getResolvedSignature(call);
    const contract = methods?.get(signature?.getDeclaration());
    if (!contract?.specializations) return contract;
    if (signature.typeParameters?.length)
      fail(`${contract.method.name.text}: external generic signature must be closed at the call`);
    if (!contract.specializations.has(signature))
      contract.specializations.set(signature, registerPort(contract, signature, true));
    return contract.specializations.get(signature);
  }
  function lowerPortArguments(call, scope) {
    return expandLiteralArguments(call.arguments).map(arg => lowerValue(arg, scope));
  }
  function issuePort(call, port, scope, steps, site) {
    steps.push({op: 'issue_port', port: port.id, site: 'call_' + site,
      args: lowerPortArguments(call, scope)});
  }
  function launchPortTask(call, port, scope, steps, site) {
    const args = lowerPortArguments(call, scope);
    const name = local();
    steps.push({op: 'task_invoke', port: port.id, site: 'call_' + site, args, name});
    return name;
  }
  function settlePortTask(task, port, name, steps, outstanding) {
    steps.push({op: 'task_wait', name, task: variable(task)});
    for (const error of port.throws) outstanding.add(error);
  }
  function unavailableSourceCall(call, scope) {
    if (call.questionDotToken || call.arguments.some(ts.isSpreadElement)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:431:75"); }
    const target = unwrapParens(call.expression);
    const member = target.questionDotToken ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:433:46") : staticMemberName(target);
    if (member === undefined) return;
    const receiver = unwrapParens(target.expression);
    if (!ts.isIdentifier(receiver) || !openReceivers.has(symbol(receiver))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:436:77"); }
    const declaration = checker.getResolvedSignature(call)?.getDeclaration();
    if (!declaration || declaration.body) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:438:43"); }
    const type = checker.getTypeAtLocation(call);
    const domain = scalarDomain(type)
      ?? (type.flags & ts.TypeFlags.Void ? 'void' : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:441:53"));
    const returns = domain && eventScalarTypes[domain];
    if (!returns) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:443:19"); }
    const {line, character} = sf.getLineAndCharacterOfPosition(call.getStart(sf));
    return {op: 'source.unavailable_call', target: target.getText(sf), returns,
      location: `${modulePath}#${entryName}:call:${line + 1}:${character + 1}`,
      operands: [lowerValue(receiver, scope), ...call.arguments.map(arg => panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:447:76"))]};
  }
  // An omitted optional callback is definitely undefined.
  // An invocation whose result is discarded is silent only if every
  // executed statement disappears under the actual binding and its tests
  // are pure. A wrapper proved silent has no await, throw or side effect.
  function quietOmittedCallback(call) {
    if (call.questionDotToken) panic.unexpected("[盲点暴力改写] omitted callback proof received an optional invocation");
    if (!call.arguments.every(sourceUndefined)) return false;
    const target = unwrapParens(call.expression);
    const helper = ts.isIdentifier(target) && symbol(target);
    if (!helper || !ts.isFunctionDeclaration(helper) || !helper.body
        || helper.parent === sf || helper.asteriskToken
        || checker.getResolvedSignature(call)?.getDeclaration() !== helper
        || !helper.parameters.length || call.arguments.length > helper.parameters.length)
      return false;
    const absent = new Set();
    for (const formal of helper.parameters) {
      if (!ts.isIdentifier(formal.name) || !formal.questionToken || formal.initializer
          || !checker.getNonNullableType(checker.getTypeAtLocation(formal)).getCallSignatures().length)
        panic.unexpected("[盲点暴力改写] omitted callback proof received an incompatible formal parameter");
      absent.add(formal);
    }

    // null means analysis proved a pure Boolean input, but not its value.
    // undefined means purity or the expression's meaning is not established.
    function predicate(expression) {
      const node = unwrapParens(expression);
      if (node.kind === ts.SyntaxKind.TrueKeyword) return true;
      if (node.kind === ts.SyntaxKind.FalseKeyword) return false;
      if (ts.isIdentifier(node) && absent.has(symbol(node))) return false;
      if (ts.isPrefixUnaryExpression(node) && node.operator === ts.SyntaxKind.ExclamationToken) {
        const operand = predicate(node.operand);
        return typeof operand === 'boolean' ? !operand : operand;
      }
      if (ts.isIdentifier(node) && inputs.has(node.text) && inputs.get(node.text) === symbol(node)
          && (checker.getTypeAtLocation(node).flags & ts.TypeFlags.BooleanLike)) return null;
      if (!ts.isBinaryExpression(node)) panic.unexpected("[盲点暴力改写] omitted callback proof cannot classify the guard expression");
      const op = node.operatorToken.kind;
      if (op === ts.SyntaxKind.EqualsEqualsEqualsToken || op === ts.SyntaxKind.ExclamationEqualsEqualsToken) {
        const left = unwrapParens(node.left), right = unwrapParens(node.right);
        const isAbsent = value => ts.isIdentifier(value) && absent.has(symbol(value));
        if ((isAbsent(left) && sourceUndefined(right)) || (isAbsent(right) && sourceUndefined(left)))
          return op === ts.SyntaxKind.EqualsEqualsEqualsToken;
        panic.unexpected("[盲点暴力改写] JSB module-event:684:remaining");
      }
      if (op !== ts.SyntaxKind.AmpersandAmpersandToken && op !== ts.SyntaxKind.BarBarToken) panic.unexpected("[盲点暴力改写] omitted callback proof cannot classify the guard operator");
      const stop = op === ts.SyntaxKind.BarBarToken;
      const left = predicate(node.left);
      if (left === undefined || left === stop) return left;
      const right = predicate(node.right);
      if (right === undefined || right === stop || left === !stop) return right;
      return null;
    }
    // The proof is about completion of this local frame only. A proven
    // bare return stops its suffix, but does not stop the calling event.
    const continues = 1, returns = 2;
    function omittedOptionalCall(expression) {
      const call = unwrapParens(expression);
      if (!ts.isCallExpression(call) || !call.questionDotToken) panic.unexpected("[盲点暴力改写] omitted callback statement is not an optional call");
      const receiver = unwrapParens(call.expression);
      // A definitely absent formal short-circuits before arguments.
      return ts.isIdentifier(receiver) && absent.has(symbol(receiver));
    }
    function quiet(statement) {
      if (ts.isBlock(statement)) {
        let exits = continues;
        for (const child of statement.statements) {
          if (!(exits & continues)) break;
          const next = quiet(child);
          if (!next) panic.unexpected("[盲点暴力改写] omitted callback block still evaluates a statement");
          exits = (exits & returns) | next;
        }
        return exits;
      }
      if (ts.isEmptyStatement(statement)) return continues;
      if (ts.isReturnStatement(statement)
          && (!statement.expression || omittedOptionalCall(statement.expression))) return returns;
      if (ts.isExpressionStatement(statement) && omittedOptionalCall(statement.expression)) return continues;
      if (!ts.isIfStatement(statement)) panic.unexpected("[盲点暴力改写] omitted callback statement has an unproved effect");
      const condition = predicate(statement.expression);
      if (condition === undefined) panic.unexpected("[盲点暴力改写] omitted callback guard has no pure Boolean proof");
      if (condition === true) return quiet(statement.thenStatement);
      const otherwise = statement.elseStatement ? quiet(statement.elseStatement) : continues;
      if (condition === false) return otherwise;
      // A pure symbolic Boolean may select either path.
      const taken = quiet(statement.thenStatement);
      return taken && otherwise ? taken | otherwise : panic.unexpected("[盲点暴力改写] omitted callback branch has an unproved effect");
    }
    return quiet(helper.body) !== 0;
  }
  function localHelperCall(call, scope, {discard = false, asyncBody = false} = {}) {
    if (call.questionDotToken || call.arguments.some(ts.isSpreadElement)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:450:75"); }
    const target = unwrapParens(call.expression);
    const helper = ts.isIdentifier(target) ? symbol(target) : undefined;
    if (!helper || !ts.isFunctionDeclaration(helper) || helper.getSourceFile() !== sf || !helper.body
        || helper.asteriskToken || (asyncBody && !helper.type)) return;
    const asynchronous = Boolean(helper.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword));
    if (asynchronous !== asyncBody) return;
    if (active.has(helper)) fail('recursive event helper is not in the closed call graph');
    const generic = Boolean(helper.typeParameters?.length);
    const signature = generic && checker.getResolvedSignature(call);
    if (generic && signature?.getDeclaration() !== helper) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:460:60"); }
    const sourceSignature = generic ? signature : !helper.type && checker.getSignatureFromDeclaration(helper);
    const inferred = sourceSignature && checker.getReturnTypeOfSignature(sourceSignature);
    const resultType = inferred && (asyncBody ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:462:48") : inferred);
    const returns = resultType ? (resultType.flags & ts.TypeFlags.Void ? 'void' : scalarDomain(resultType))
      : (asyncBody ? hostType(promiseValue(helper.type), checker) : formalDomain(helper));
    const privateRecord = !asyncBody && Object.hasOwn(types, returns);
    if ((!asyncBody && (returns === 'void') !== discard)
        || (!privateRecord && !['number', 'bool', 'text', 'void'].includes(returns))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:467:87"); }
    const domain = generic ? (_, index) => {
      const formal = signature.parameters[index];
      return formal && scalarDomain(checker.getTypeOfSymbolAtLocation(formal, call));
    } : formalDomain;
    const params = closedFormals(helper.parameters, 'local helper', domain);
    if (params.some(param => !param.type)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:473:44"); }
    if (params.length !== call.arguments.length) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:474:50"); }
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
      t.flags & (ts.TypeFlags.Null | ts.TypeFlags.StringLike))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:525:65"); }
    const eq = value => ({op: 'value.text_equal', left: acquired, right: {op: 'const', type: 'text?', value}});
    return nullish ? eq(null) : nullable ? {op: 'or', left: eq(null), right: eq('')} : eq('');
  }
  function acquireLocalRecord(literal, scope, steps) {
    const fields = new Map();
    for (const property of literal.properties) {
      const initializer = ts.isShorthandPropertyAssignment(property) ? property.name
        : ts.isPropertyAssignment(property) ? property.initializer : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:533:70");
      if (!initializer || !ts.isIdentifier(property.name)
          || property.name.text === '__proto__' || fields.has(property.name.text)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:535:84"); }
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
        || !(ts.isPrefixUnaryExpression(incrementor) || ts.isPostfixUnaryExpression(incrementor))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:554:100"); }
    const [counter] = initializer.declarations;
    const tested = unwrapParens(condition.left);
    const updated = unwrapParens(incrementor.operand);
    if (!counter.initializer || !ts.isIdentifier(counter.name) || !ts.isIdentifier(tested)
        || !ts.isIdentifier(updated) || symbol(tested) !== counter || symbol(updated) !== counter) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:559:100"); }
    const increasing = incrementor.operator === ts.SyntaxKind.PlusPlusToken;
    if (!increasing && incrementor.operator !== ts.SyntaxKind.MinusMinusToken)
      fail('event loop requires a unit increment or decrement');
    const operator = condition.operatorToken.kind;
    const strict = operator === (increasing ? ts.SyntaxKind.LessThanToken : ts.SyntaxKind.GreaterThanToken);
    const inclusive = operator === (increasing ? ts.SyntaxKind.LessThanEqualsToken : ts.SyntaxKind.GreaterThanEqualsToken);
    if (!strict && !inclusive) fail('event loop test must approach its bound');
    function knownInteger(expression) {
      const node = unwrapParens(expression);
      const direct = exactIntegerLiteral(node, sf);
      if (direct !== undefined) return direct;
      const declaration = ts.isIdentifier(node) && scope.get(node.text)?.declaration;
      return declaration && declaration === symbol(node) && ts.isVariableDeclaration(declaration)
        && (declaration.parent.flags & ts.NodeFlags.Const) && declaration.initializer
        ? exactIntegerLiteral(declaration.initializer, sf) : undefined;
    }
    const location = modulePath + '#' + entryName;
    const start = knownInteger(counter.initializer);
    const end = knownInteger(condition.right);
    if (start === undefined || end === undefined
        || !Number.isSafeInteger(Number(start)) || !Number.isSafeInteger(Number(end)))
      fail(location + ': event loop bounds must be exact safe integers');
    // Every executed index lies between safe endpoints. An inclusive
    // extreme may leave +/-2^53 after the final update: that value is
    // representable, and the next comparison exits without reading the body.
    const step = increasing ? 1n : -1n;
    const distance = (BigInt(end) - BigInt(start)) * step + BigInt(inclusive);
    const count = distance > 0n ? distance : 0n;
    const bound = Number(count);
    if (!Number.isSafeInteger(bound))
      panic.capacity('event loop iteration count exceeds the exact replay limit',
        {location, target: entryName});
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
  // A returned recovery guarded by an exact declared constructor, followed
  // only by rethrow of the same catch binding, is a typed handler. Other
  // failures bypass it unchanged; the AST test need not read a payload.
  function selectiveRejectionHandler(clause, classes) {
    const binding = clause.variableDeclaration;
    if (!binding || !ts.isIdentifier(binding.name)) return;
    const [branch, rethrow] = clause.block.statements;
    if (clause.block.statements.length !== 2 || !ts.isIfStatement(branch)
        || branch.elseStatement || !ts.isThrowStatement(rethrow)) return;
    const test = unwrapParens(branch.expression);
    const sameBinding = operand => {
      const value = unwrapParens(operand);
      return ts.isIdentifier(value) && symbol(value) === binding;
    };
    if (!sameBinding(rethrow.expression) || !ts.isBinaryExpression(test)
        || test.operatorToken.kind !== ts.SyntaxKind.InstanceOfKeyword || !sameBinding(test.left)) return;
    const constructor = unwrapParens(test.right);
    if (!ts.isIdentifier(constructor)) return;
    const declaration = symbol(constructor);
    if (declaration?.parent !== sf || !closedErrorDeclaration(declaration, checker, sf)
        || !declaration.name || !classes.includes(declaration.name.text)) return;
    const selected = branch.thenStatement;
    const body = ts.isBlock(selected) ? selected.statements : [selected];
    if (body.length !== 1 || !ts.isReturnStatement(body[0])) return;
    return {className: declaration.name.text, body: selected, statements: body};
  }

  function sequence(block, caught, caughtTypes, enclosing = new Map(), outstanding = new Set(),
      statements = block.statements, returns = result, inLoop = false, mutableRecord = false) {
    const action = inActionScope();
    const scope = new Map(enclosing);
    const steps = [];
    const locals = new Map();
    function assignmentValue(expression, prelude) {
      const value = unwrapParens(expression);
      if (!action && !caught && ts.isAwaitExpression(value)) {
        const call = unwrapParens(value.expression);
        if (ts.isCallExpression(call) && !externalCall(call)) {
          const awaited = localHelperCall(call, scope, {asyncBody: true});
          // A closed local await obtains the helper's completion once. No
          // external task or receipt is introduced at this assignment site.
          if (awaited) {
            const completion = local();
            prelude.push({op: 'let', name: completion, value: awaited});
            return variable(completion);
          }
        }
      }
      return lowerValue(expression, scope);
    }
    // A discarded assignment evaluates its RHS and writes exactly as a
    // statement would, whether it stands alone or is the operand of return void.
    function discardAssignment(expression) {
      if (ts.isBinaryExpression(expression)
          && expression.operatorToken.kind === ts.SyntaxKind.EqualsToken
          && ts.isIdentifier(expression.left)) {
        const target = expression.left;
        const binding = scope.get(target.text);
        if (binding?.writable && !binding.task && symbol(target) === binding.declaration) {
          steps.push({op: 'assign_local', name: binding.transport ?? target.text,
            value: lowerValue(expression.right, scope)});
          return true;
        }
      }
      if (
        ts.isBinaryExpression(expression) &&
        [ts.SyntaxKind.EqualsToken, ts.SyntaxKind.PlusEqualsToken, ts.SyntaxKind.BarBarEqualsToken,
          ts.SyntaxKind.QuestionQuestionEqualsToken].includes(expression.operatorToken.kind) &&
        staticMemberName(expression.left) !== undefined
      ) {
        const target = [];
        let root = expression.left, name;
        while ((name = staticMemberName(root)) !== undefined) {
          target.unshift(name);
          root = unwrapParens(root.expression);
        }
        const {left, right, operatorToken} = expression;
        const operator = operatorToken.kind;
        const logical = [ts.SyntaxKind.BarBarEqualsToken, ts.SyntaxKind.QuestionQuestionEqualsToken].includes(operator);
        const assignedValue = acquiredLeft => {
          if (logical || operator === ts.SyntaxKind.EqualsToken) return lowerValue(right, scope);
          const domains = [left, right].map(value => scalarDomain(checker.getTypeAtLocation(value)));
          const [leftDomain, rightDomain] = domains;
          if (leftDomain !== rightDomain || !['number', 'text'].includes(leftDomain)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:756:87"); }
          // The target path has a fixed, checked root. JS reads its old
          // value before the RHS; the following write publishes the result.
          const operands = {left: acquiredLeft ?? lowerValue(left, scope), right: lowerValue(right, scope)};
          if (leftDomain === 'text') return {op: 'value.text_concat', ...operands};
          return {op: 'exact_decimal_binary', operator: 'Add', ...operands};
        };
        if (localObject(root, scope)) {
          const selectedField = target.length === 1 && sourceDataField(root, target[0], scope);
          const optional = selectedField?.borrowed ? selectedField : undefined;
          if (!optional && (target.length !== 1 || !localFieldDomain(left))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:766:63"); }
          let value;
          if (optional && operator === ts.SyntaxKind.EqualsToken) {
            const undefinedValue = sourceUndefined(right);
            value = undefinedValue ? {op: 'value.undefined'} : assignedValue();
            if (optional.domain.endsWith(undefinedSuffix)
                && (undefinedValue || scalarDomain(checker.getTypeAtLocation(right)))) {
              const base = optional.domain.slice(0, -undefinedSuffix.length);
              value = {op: 'widen_union', value, returns: `union<${eventScalarTypes[base]}|undefined>`};
            }
          } else {
            if (optional) fail('optional parameter fields currently require a simple assignment');
            value = assignedValue();
          }
          const write = {op: 'store_object_field', object: lowerValue(root, scope), field: target[0], value};
          if (logical) {
            const previous = lowerValue(left, scope);
            steps.push({op: 'guarded', condition: logicalGuard(left, previous, operator), body: [write]});
          } else {
            steps.push(write);
          }
          return true;
        }
        if (ts.isIdentifier(root)) {
          const slot = scope.get(root.text);
          if (((slot) == null ? undefined : panic.unexpected("coverage blind spot: d299060b0:tools/frontend/module-event.mjs:762:19")) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:778:37")) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:778:72"); }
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
              symbol(receiver) !== stateDeclarations.get(receiver.text)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:801:74"); }
          const path = [receiver.text, ...target];
          const previous = {op: 'source.state_value', path};
          const prelude = [];
          const value = operator === ts.SyntaxKind.EqualsToken
            ? assignmentValue(right, prelude) : assignedValue(previous);
          const write = {op: 'write_state', target: path, value};
          if (!logical) return [...prelude, write];
          const key = local(), acquired = variable(key);
          const condition = logicalGuard(left, acquired, operator);
          return [{op: 'let', name: key, value: previous}, {op: 'guarded', condition, body: [write]}];
        }
        steps.push(...stateWrite(root));
        return true;
      }
      return false;
    }
    let before = block.getFirstToken(sf).end;
    let uninitialized;
    for (let index = 0; index <= statements.length; index++) {
      const st = statements[index];
      const end = st ? st.getStart(sf) : block.end - 1;
      for (const {text, line} of directives.after(before, end)) {
        const binding = /^([A-Za-z_$][\w$]*)\s*(\+=|=(?!=))/.exec(text);
        if (!binding || !locals.get(binding[1]) || scope.get(binding[1])?.transport
            || uninitialized && (binding[1] !== uninitialized || binding[2] !== '='))
          fail('local IR requires a writable local assignment in this block and must initialize any pending binding');
        const slot = scope.get(binding[1]);
        const type = checker.getTypeAtLocation(slot.declaration.name);
        // A literal or a literal union is not a writable general number slot.
        const destination = type.flags === ts.TypeFlags.String ? 'text' : checker.typeToString(type);
        steps.push({op: 'local_ir', source: {
          text, location: modulePath + ':' + line, destination_type: destination,
          ...(hasLocalDirectiveNamespace(checker, st ?? block) && {official_n: true}),
        }});
        if (uninitialized === binding[1]) slot.assignedByDirective = true;
        uninitialized = undefined;
      }
      if (!st) break;
      before = st.end;
      // Declaration binding is established by TypeScript, with no body
      // evaluation until an actual call.
      if (action && ts.isFunctionDeclaration(st) && st.body) continue;
      if (action && ts.isForStatement(st)) {
        const loop = countedLoop(st, scope);
        if (loop) {
          // Both the initial value and comparison bound are pure literals.
          if (loop.bound === 0) continue;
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
              && (!binding.propertyName || ts.isIdentifier(binding.propertyName)
                || ts.isStringLiteral(binding.propertyName)))) {
          // Acquire the entire literal before introducing any of the bindings.
          const fields = acquireLocalRecord(unwrapParens(init), scope, steps);
          for (const binding of dec.name.elements) {
            const name = binding.name.text;
            const field = fields.get((binding.propertyName ?? binding.name).text);
            if (!field || scope.has(name) || inputs.has(name))
              { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:633:15"); }
            steps.push({op: 'let', name, value: variable(field)});
            scope.set(name, {declaration: binding});
            locals.set(name, writable);
          }
          continue;
        }
        if (!ts.isIdentifier(dec.name)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:640:41"); }
        const name = dec.name.text;
        const transport = scope.has(name) || inputs.has(name) ? local() : undefined;
        const slot = transport ?? name;
        const track = (options = {}) => scope.set(name, {declaration: dec, transport, writable, ...options});
        locals.set(name, writable);
        if (!init) {
          if (!writable || !dec.type) fail('uninitialized event local needs one writable, explicitly typed binding');
          const next = statements[index + 1]?.getStart(sf) ?? block.end - 1;
          if (directives.initializesAfter(st.end, next, name)) {
            if (uninitialized || transport) panic.unexpected("[盲点暴力改写] JSB module-event:959:45:959:117");
            track({assignedByDirective: false});
            uninitialized = name;
          } else {
            track();
            steps.push({op: 'declare_local', name: slot});
          }
          continue;
        }
        if (action && ts.isObjectLiteralExpression(init) && !writable) {
          const recordFields = acquireLocalRecord(init, scope, steps);
          const scalarFields = init.properties.every(property => localFieldDomain(property.name));
          if (scalarFields) {
            steps.push({op: 'let', name: slot, value: constructLocalRecord(recordFields)});
            track({localObject: true});
          } else { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:658:18"); }
          continue;
        }
        const initializer = unwrapParens(init);
        if (action && !writable && ts.isCallExpression(initializer) && unreferencedName(dec.name, sf)) {
          const port = externalCall(initializer);
          if (port?.effect === 'async-barrier') {
            locals.delete(name);
            issuePort(initializer, port, scope, steps, st.getStart(sf));
            continue;
          }
        }
        const wait = ts.isAwaitExpression(initializer);
        const argument = wait ? unwrapParens(initializer.expression) : initializer;
        if (!action && !wait && !writable && ts.isIdentifier(argument)) {
          const pending = scope.get(argument.text);
          if (pending?.task && pending.declaration === symbol(argument)) {
            locals.delete(name);
            track({task: pending.task});
            continue;
          }
        }
        if (!action && wait && ts.isIdentifier(argument)) {
          const pending = scope.get(argument.text);
          if (!pending?.task || pending.declaration !== symbol(argument)) panic.unexpected("coverage blind spot: frontend/module-event.mjs:384:75");
          steps.push({op: 'task_wait', name: slot, task: variable(pending.task)});
          track();
          continue;
        }
        if (!action && ts.isCallExpression(argument)) {
          const port = externalCall(argument);
          if (port?.effect === 'async-barrier') {
            const task = launchPortTask(argument, port, scope, steps, st.getStart(sf));
            if (wait) {
              settlePortTask(task, port, slot, steps, outstanding);
              track();
            } else {
              if (port.throws.length) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:692:39"); }
              // Pending task handles are not writable targets for local IR.
              locals.delete(name);
              track({task});
            }
            continue;
          }
          if (wait) {
            const call = localHelperCall(argument, scope, {asyncBody: true});
            if (!call) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:701:24"); }
            // This adapter's catch carrier matches declared port exception
            // classes. A local rejection can carry an arbitrary source value.
            for (let node = st; node !== fn; node = node.parent) {
              const parent = node.parent;
              if (ts.isTryStatement(parent) && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:706:48") && panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:706:76"))
                { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:707:17"); }
            }
            steps.push({op: 'let', name: slot, value: call});
            track();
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
        steps.push({ op: 'let', name: slot, value });
        const objectAlias = action && Boolean(localObjectValue(init, value, scope));
        // Preserve a captured immutable union. Do not infer its IR carrier
        // from the annotation alone: an already defined initializer is scalar.
        const optionalScalar = action && !writable
          ? definedScalarDomain(checker.getTypeAtLocation(init)) : undefined;
        track({localObject: objectAlias, optionalScalar});
        continue;
      }
      if (ts.isExpressionStatement(st) && discardAssignment(st.expression)) continue;
      if (ts.isReturnStatement(st)) {
        const expression = st.expression && unwrapParens(st.expression);
        if (returns === 'void' && expression && ts.isVoidExpression(expression)) {
          const operand = unwrapParens(expression.expression);
          const port = action && externalCall(operand);
          if (port?.effect === 'async-barrier') {
            issuePort(operand, port, scope, steps, st.getStart(sf));
          } else if (!discardAssignment(operand)) {
            steps.push({op: 'discard', value: lowerValue(operand, scope)});
          }
          steps.push(voidReturn());
          continue;
        }
      }
      if ((action || returns !== 'void') && ts.isReturnStatement(st)) {
        const expression = st.expression && unwrapParens(st.expression);
        if (returns === 'void' ? Boolean(st.expression) : !st.expression)
          { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:822:11"); }
        if (!action && expression && ts.isAwaitExpression(expression)) {
          const call = unwrapParens(expression.expression);
          const port = externalCall(call);
          if (port?.effect === 'async-barrier') {
            const task = launchPortTask(call, port, scope, steps, st.getStart(sf));
            const receipt = local();
            settlePortTask(task, port, receipt, steps, outstanding);
            steps.push({op: 'return', value: variable(receipt)});
            continue;
          }
        }
        if (returns === 'ref?') {
          if (mutableRecord && localObject(expression, scope)) {
            steps.push({op: 'return', value: lowerValue(expression, scope)});
            continue;
          }
          if (!ts.isObjectLiteralExpression(expression)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:828:58"); }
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
      const directThrow = statement => {
        if (!ts.isThrowStatement(statement)) return;
        const literal = directThrowLiteral(statement.expression, checker, sf);
        if (literal) return {op: 'throw_value', value: literal};
        const operand = unwrapParens(statement.expression);
        if (ts.isIdentifier(operand) && inputs.get(operand.text) === symbol(operand)
            && ['number', 'bool', 'text'].includes(parameters[operand.text]?.type)) {
          return {op: 'throw_value', value: variable(operand.text)};
        }
      };
      const raisedDirect = action && directThrow(st);
      if (raisedDirect) {
        steps.push(raisedDirect);
        continue;
      }
      if (action && ts.isIfStatement(st) && !st.elseStatement
          && checker.getTypeAtLocation(st.expression).flags & ts.TypeFlags.BooleanLike) {
        const raised = directThrow(st.thenStatement);
        if (raised) {
          steps.push({op: 'branch', condition: lowerValue(st.expression, scope), yes: [raised], no: []});
          continue;
        }
      }
      if (action && ts.isIfStatement(st) && !st.elseStatement
          && ts.isReturnStatement(st.thenStatement) && !st.thenStatement.expression
          && checker.getTypeAtLocation(st.expression).flags & ts.TypeFlags.BooleanLike) {
        const test = lowerValue(st.expression, scope);
        if (inLoop) {
          // This return exits the function, not just the iteration.
          steps.push({op: 'guarded', condition: test, body: [voidReturn()]});
          continue;
        }
        const condition = {op: 'not', value: test};
        // The opposite arm reaches the end of this void function. Keep the
        // following statements in the admitted branch without moving effects.
        const suffix = sequence(block, caught, caughtTypes, scope, outstanding, statements.slice(index + 1), returns);
        steps.push({op: 'guarded', condition, body: suffix});
        break;
      }
      if (ts.isIfStatement(st)
          && checker.getTypeAtLocation(st.expression).flags & ts.TypeFlags.BooleanLike) {
        function arm(statement) {
          if (!statement) return [];
          const body = ts.isBlock(statement) ? statement.statements : [statement];
          return sequence(statement, caught, caughtTypes, scope, outstanding, body, returns, inLoop, mutableRecord);
        }
        steps.push({op: 'branch', condition: lowerValue(st.expression, scope),
          yes: arm(st.thenStatement), no: arm(st.elseStatement)});
        continue;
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
          if (port?.effect === 'async-barrier') {
            issuePort(call, port, scope, steps, st.getStart(sf));
            continue;
          }
          if (port && !detached && port.effect === 'sync' && !port.params.length && !port.throws.length) {
            steps.push({op: 'call_sync', port: port.id, target: port.endpoint, site: 'sync_' + st.getStart(sf)});
            continue;
          }
          const unavailable = unavailableSourceCall(call, scope);
          if (unavailable) {
            steps.push({op: 'discard', value: unavailable});
            continue;
          }
          if (!detached && quietOmittedCallback(call)) continue;
          const lowered = !detached && localHelperCall(call, scope, {discard: true});
          if (lowered) {
            steps.push({op: 'invoke_discard', call: lowered});
            continue;
          }
          const target = unwrapParens(call.expression);
          expectCondition(ts.isIdentifier(target), 'unexpected helper call target');
          const helper = symbol(target);
          if (helper && ts.isFunctionDeclaration(helper) && helper.getSourceFile() === sf && helper.body
              && !((helper.typeParameters) == null ? undefined : panic.unexpected("coverage blind spot: d299060b0:tools/frontend/module-event.mjs:882:40")) && !helper.asteriskToken && !active.has(helper)) {
            // This shortcut proves a zero-argument wrapper around one
            // detached port call. Other helpers go through full lowering.
            if (detached && !helper.parameters.length && !call.arguments.length
                && helper.body.statements.length === 1
                && helper.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword)) {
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
      if (!action && ts.isExpressionStatement(st)) {
        const expression = unwrapParens(st.expression);
        if (ts.isAwaitExpression(expression)) {
          const call = unwrapParens(expression.expression);
          const port = externalCall(call);
          if (port?.effect === 'async-barrier') {
            // Ignoring the value does not remove either the call or its wait.
            const task = launchPortTask(call, port, scope, steps, st.getStart(sf));
            settlePortTask(task, port, local(), steps, outstanding);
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
        const selective = selectiveRejectionHandler(st.catchClause, classes);
        if (selective) {
          const selected = [selective.className];
          const handler = sequence(selective.body, name, selected, scope, escapes, selective.statements, returns);
          for (const error of classes) if (error !== selective.className) outstanding.add(error);
          for (const error of escapes) outstanding.add(error);
          steps.push({op: 'catch', classes: selected, body, handler});
          continue;
        }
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
      panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-event.mjs:959:7");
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
  const unprovedAssignments = errors.filter(d => d.code === 2454
    && (d.file !== sf || !typedIRReads.has(d.start)));
  if (unprovedAssignments.length) assertTypeScript(sf, checker, unprovedAssignments);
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
      if (node.op === 'source.state_value' || node.op === 'source.state_has_field') retain(node.path);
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
