import { panic } from '../diagnostics/internal.mjs';
// Prepared module declarations supply the public identity of a component prop
// and the types of its instance state. Initial values describe field types only.
import ts from 'typescript';
import { definedModuleExport, isLocalExportList, isNullableTextType, lowerExpression, parseSourceModule, unreferencedName, unwrapParens } from './source-syntax.mjs';
import { checkedTypeScript } from './typed-module.mjs';
import { localDirectives } from './local-directives.mjs';
import { isOfficialNamespaceImport, standardCalls } from './standard-library.mjs';

function fail(detail) {
  throw new Error(`SCENARIO_MODULE_INPUT: ${detail}`);
}

export function closedErrorDeclaration(declared, checker, sf) {
  if (!declared || declared.getSourceFile() !== sf || !ts.isClassDeclaration(declared)
      || declared.members.length || declared.modifiers?.some(ts.isDecorator)) return false;
  const heritage = declared.heritageClauses?.flatMap(clause => clause.types) ?? [];
  // A declared rejection may carry an ordinary project object, not only Error.
  if (!heritage.length) return true;
  return heritage.length === 1 && heritage[0].expression.getText() === 'Error'
    && checker.getSymbolAtLocation(heritage[0].expression)?.declarations?.every(
      declaration => declaration.getSourceFile().isDeclarationFile);
}

export function rejectionNames(method, checker, sf, reject = fail) {
  const names = new Set();
  const tags = [...ts.getJSDocTags(method)];
  // A JSDoc on the opening brace's line can qualify only the first member.
  if (method === method.parent.members[0]) {
    ts.forEachTrailingCommentRange(sf.text, method.pos, (start, end) => {
      const doc = ts.parseIsolatedJSDocComment(sf.text, start, end - start)?.jsDoc;
      if (doc?.tags) tags.push(...doc.tags);
    });
  }
  for (const tag of tags) {
    if (tag.tagName.text !== 'N') continue;
    const name = typeof tag.comment === 'string' && /^rejects\s+([A-Za-z_$][\w$]*)$/.exec(tag.comment.trim())?.[1];
    if (!name) reject('external method requires explicit @N rejects ErrorType tags');
    const declared = checker.resolveName(name, method, ts.SymbolFlags.Value, false)?.valueDeclaration;
    if (!declared && name === 'ExternalFailure') {
      names.add(name);
      continue;
    }
    if (!closedErrorDeclaration(declared, checker, sf)) {
      reject('unresolved project exception declaration ' + name);
    }
    names.add(name);
  }
  return [...names];
}

export function singleAnnotatedBinding(statement, message, reject = fail) {
  const declarations = statement.declarationList.declarations;
  if (declarations.length !== 1 || !ts.isIdentifier(declarations[0].name)) reject(message);
  return declarations[0];
}

export function stateBinding(decl, name, originPath, checker) {
  const type = checker.getTypeAtLocation(decl.name);
  const fields = literalShape(decl.initializer, type, checker, originPath);
  if (typeof fields !== 'object') panic.unexpected("coverage blind spot: frontend/module-projection.mjs:22:35");
  return {source: `${originPath}#${name}`, fields};
}

function optionalScalarField(field, checker, site, originPath) {
  if (!(field.flags & ts.SymbolFlags.Optional)) return;
  const value = checker.getTypeOfSymbolAtLocation(field, site);
  const present = checker.getNonNullableType(value);
  const domain = present.flags === ts.TypeFlags.Number ? 'number'
    : present.flags === ts.TypeFlags.String ? 'text'
    : present.flags & ts.TypeFlags.Boolean ? 'bool' : undefined;
  const members = value.isUnion() ? value.types : [value];
  if (!domain || members.some(type =>
    !(type === present || type.flags === ts.TypeFlags.Undefined || domain === 'bool' && type.flags & ts.TypeFlags.BooleanLiteral)))
    fail(`${originPath}: optional state field requires a checked scalar value for ${field.name} (${checker.typeToString(value)})`);
  const admitsUndefined = members.some(type => type.flags & ts.TypeFlags.Undefined);
  return {optional: true, type: domain + (admitsUndefined ? ' | undefined' : '')};
}

// These primitive arithmetic expressions only establish a field's type.
function numericInitializer(expression) {
  const node = unwrapParens(expression);
  return ts.isNumericLiteral(node) || ts.isBinaryExpression(node)
    && [ts.SyntaxKind.PlusToken, ts.SyntaxKind.MinusToken, ts.SyntaxKind.AsteriskToken].includes(node.operatorToken.kind)
    && numericInitializer(node.left) && numericInitializer(node.right);
}

function literalShape(node, type, checker, originPath) {
  if (node && ts.isObjectLiteralExpression(node)) {
    if (type.isUnion() || checker.getIndexInfosOfType(type).length) {
      fail(`${originPath}: @entryState requires a closed record type without alternate shapes or index signatures`);
    }
    const properties = new Map(type.getProperties().map(property => [property.getName(), property]));
    const fields = Object.create(null);
    for (const property of node.properties) {
      // A quoted identifier names the same field; arbitrary keys still need
      // an agreed PERS path contract and are outside this admission change.
      const name = ts.isPropertyAssignment(property)
        && (ts.isIdentifier(property.name)
          || (ts.isStringLiteral(property.name) && ts.isIdentifierText(property.name.text, ts.ScriptTarget.ES2022)))
        ? property.name.text : panic.unexpected("[盲点暴力改写] JSB module-projection:101:30:101:41");
      if (name === undefined || name === '__proto__' || Object.hasOwn(fields, name)) {
        fail('@entryState requires a plain data record with distinct named properties');
      }
      const field = properties.get(name);
      if (!field) panic.unexpected("[盲点暴力改写] state initializer field has no compiler declaration");
      const optional = optionalScalarField(field, checker, property.name, originPath);
      if (optional) {
        const value = unwrapParens(property.initializer);
        if (!inertStateInitializer(value) && !(ts.isIdentifier(value) && value.text === 'undefined' &&
          checker.getTypeAtLocation(value).flags === ts.TypeFlags.Undefined)) {
          fail(`${originPath}: @entryState optional initializer must be inert for ${name}`);
        }
      }
      fields[name] = optional ?? literalShape(property.initializer,
        checker.getTypeOfSymbolAtLocation(field, property.name), checker, originPath);
    }
    if (properties.size !== Object.keys(fields).length) {
      for (const [name, field] of properties) {
        if (!Object.hasOwn(fields, name)) {
          if (name === '__proto__') fail('@entryState does not admit a prototype field');
          fields[name] = optionalScalarField(field, checker, node, originPath);
          if (!fields[name]) panic.unexpected("[盲点暴力改写] state initializer omits a required contract field");
        }
      }
    }
    return fields;
  }
  const kind = node?.kind;
  if (node && type.flags & ts.TypeFlags.Number && numericInitializer(node)) return 'number';
  if ((kind === ts.SyntaxKind.TrueKeyword || kind === ts.SyntaxKind.FalseKeyword)
      && type.flags & ts.TypeFlags.Boolean) return 'bool';
  if (kind === ts.SyntaxKind.StringLiteral
      && (type.flags & ts.TypeFlags.StringLike
        || type.isUnion() && type.types.every(member => member.flags & ts.TypeFlags.StringLike))) return 'text';
  if ((kind === ts.SyntaxKind.StringLiteral || kind === ts.SyntaxKind.NullKeyword)
      && isNullableTextType(type)) return 'text?';
  panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:111:3");
}

export function normalizerMarkers(node, reject = fail) {
  const markers = new Map();
  for (const tag of ts.getJSDocTags(node)) {
    if (tag.tagName.text !== 'N') continue;
    const raw = typeof tag.comment === 'string' ? tag.comment.trim() : '';
    const marker = /^(entryState|external|componentProp)(?:\s+([^\s]+))?$/.exec(raw);
    if (!marker || (marker[1] === 'componentProp') !== Boolean(marker[2])) {
      reject('unknown or malformed @N marker: ' + raw);
    }
    if (markers.has(marker[1])) {
      if (marker[1] === 'entryState') continue;
      reject('duplicate @N marker: ' + marker[1]);
    }
    markers.set(marker[1], marker[2] ?? true);
  }
  return markers;
}

// Retain an already checked field or whole record in the state observations.
export function retainStateField(environment, root, path, source, type) {
  environment[root] ??= {kind: 'state', source, fields: Object.create(null)};
  let observed = environment[root].fields;
  for (const name of path.slice(0, -1)) observed = observed[name] ??= Object.create(null);
  if (path.length) observed[path.at(-1)] = type;
  else { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:135:8"); }
}

const primitiveLiterals = new Set([ts.SyntaxKind.NumericLiteral, ts.SyntaxKind.StringLiteral,
  ts.SyntaxKind.NoSubstitutionTemplateLiteral, ts.SyntaxKind.TrueKeyword, ts.SyntaxKind.FalseKeyword,
  ts.SyntaxKind.NullKeyword]);

function unusedPrimitive(declaration, sf) {
  return ts.isIdentifier(declaration.name) && primitiveLiterals.has(declaration.initializer?.kind)
    && unreferencedName(declaration.name, sf);
}

// An unreferenced VO's inert launch-time initializer describes neither a read
// nor an effect of the selected projection. Never discard a call, accessor,
// spread, or computed key under this rule.
function inertStateInitializer(expression) {
  if (!expression) panic.unexpected("[盲点暴力改写] state declaration has no startup initializer");
  const value = unwrapParens(expression);
  return primitiveLiterals.has(value.kind) || numericInitializer(value)
    || ts.isObjectLiteralExpression(value) && value.properties.every(property =>
      ts.isPropertyAssignment(property)
      && (ts.isIdentifier(property.name) || ts.isStringLiteral(property.name)
        || ts.isNumericLiteral(property.name))
      && inertStateInitializer(property.initializer));
}

function projectionRecordResult(type, checker, location) {
  const types = Object.create(null);
  const declaredTypes = new Map();
  const source = location.getSourceFile();
  const identifier = name => ts.isIdentifierText(name, ts.ScriptTarget.ES2022);

  function fieldType(field) {
    if (isNullableTextType(field)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:154:36"); }
    const alternatives = field.isUnion() ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:155:44") : [field];
    for (const [flag, domain] of [[ts.TypeFlags.NumberLike, 'number'],
      [ts.TypeFlags.BooleanLike, 'bool'], [ts.TypeFlags.StringLike, 'text']]) {
      if (alternatives.every(member => member.flags & flag)) return domain;
    }
    return panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:160:12");
  }

  function recordType(record) {
    const symbol = record.aliasSymbol ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:164:42");
    const name = symbol?.name;
    const properties = checker.getPropertiesOfType(record);
    if (!(record.flags & ts.TypeFlags.Object) || !name || !identifier(name)
        || !symbol.declarations?.every(part => part.getSourceFile() === source
          && (ts.isTypeAliasDeclaration(part) || panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:169:50")))
        || checker.getIndexInfosOfType(record).length || !properties.length) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:170:78"); }
    if (declaredTypes.has(name)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:173:34"); }
    declaredTypes.set(name, record);
    const fields = Object.create(null);
    types[name] = {fields};
    for (const property of properties) {
      const field = property.getName();
      if (property.flags & ts.SymbolFlags.Optional || !identifier(field)
          || !property.declarations?.every(ts.isPropertySignature)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:183:69"); }
      fields[field] = fieldType(checker.getTypeOfSymbolAtLocation(property, location));
    }
    return name;
  }

  const name = recordType(type);
  return {name, types};
}

export function readModuleProjection(modulePath, source, entryName, compilerOptions) {
  const sf = parseSourceModule(modulePath, source);
  const states = new Map();
  const fn = definedModuleExport(sf, entryName, fail);
  const usesStandard = sf.statements.some(isOfficialNamespaceImport);
  const checker = checkedTypeScript(modulePath, sf, fail, {allowOfficial: usesStandard, ...compilerOptions});
  const lowerOfficial = usesStandard && standardCalls(checker, fail);
  for (const statement of sf.statements) {
    const markers = normalizerMarkers(statement);
    if (!markers.has('entryState')) {
      // An ambient port declaration adds a type contract, not an initializer.
      if (markers.size === 1 && markers.has('external') && ts.isVariableStatement(statement)
          && statement.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.DeclareKeyword)) continue;
      if (markers.size && !(ts.isFunctionDeclaration(statement)
          && markers.size === 1 && markers.has('componentProp'))) {
        fail('component projection has a misplaced @N marker');
      }
      if (ts.isFunctionDeclaration(statement) || ts.isTypeAliasDeclaration(statement)
          || ts.isInterfaceDeclaration(statement) || isLocalExportList(statement)
          || isOfficialNamespaceImport(statement)) continue;
      if (ts.isVariableStatement(statement) && !(statement.declarationList.flags & ts.NodeFlags.Using)
          && statement.declarationList.declarations.every(decl => unusedPrimitive(decl, sf))) continue;
      panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:216:7");
    }
    if (!ts.isVariableStatement(statement) || markers.size !== 1) fail('@N entryState only marks one state declaration');
    const decl = singleAnnotatedBinding(statement, '@N entryState must mark one named binding');
    if (!(statement.declarationList.flags & ts.NodeFlags.Using)
        && unreferencedName(decl.name, sf) && inertStateInitializer(decl.initializer)) continue;
    const name = decl.name.text;
    states.set(name, stateBinding(decl, name, modulePath, checker));
  }
  const statements = fn.body.statements;
  const returned = statements.at(-1);
  if (fn.modifiers?.some((m) => m.kind === ts.SyntaxKind.AsyncKeyword)
      || fn.asteriskToken || fn.parameters.length
      || !returned || !ts.isReturnStatement(returned) || !returned.expression) {
    fail(`prepared component projection ${entryName} requires a synchronous exported function with a return expression and no parameters`);
  }
  const prop = normalizerMarkers(fn).get('componentProp');
  if (typeof prop !== 'string' || !/^[\w.-]+#[\w.-]+\.[\w-]+$/.test(prop)) fail(`missing or invalid @N componentProp on ${entryName}`);
  localDirectives(sf, sf).requireConsumed();
  const locals = [];
  const literalKeys = new Map();
  const knownStateKey = source => {
    const value = unwrapParens(source);
    if (ts.isStringLiteralLike(value)) return value.text;
    if (ts.isIdentifier(value)) {
      return literalKeys.get(checker.getSymbolAtLocation(value)?.valueDeclaration);
    }
  };
  function lowerLiteralKey(node, lower) {
    if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.InKeyword) {
      const record = lower(node.right);
      const presence = source => {
        const key = knownStateKey(source);
        if (key !== undefined) return {op: 'has-state-field', key, record};
        const selected = unwrapParens(source);
        if (ts.isConditionalExpression(selected)) {
          // The selected key is known in each branch; the same record is
          // observed only in that branch, after selecting the key.
          return {op: 'select', condition: lower(selected.condition),
            whenTrue: presence(selected.whenTrue), whenFalse: presence(selected.whenFalse)};
        }
        fail(`${modulePath}#${entryName}: projection key presence requires a statically bound state field`);
      };
      return presence(node.left);
    }
    if (!ts.isElementAccessExpression(node) || node.questionDotToken) return;
    const binding = checker.getSymbolAtLocation(unwrapParens(node.argumentExpression))?.valueDeclaration;
    const key = literalKeys.get(binding);
    if (key === undefined) return;
    const base = lower(node.expression);
    if (base.op === 'read' || base.op === 'var') {
      return {op: 'read', target: [...(base.target ?? [base.name]), key]};
    }
  }
  function lowerProjectionExtension(node, lower) {
    if (lowerOfficial && ts.isCallExpression(node) && ts.isPropertyAccessExpression(node.expression)
        && ['round', 'multiply'].includes(node.expression.name.text)) {
      const official = lowerOfficial(node, lower);
      if (official !== undefined) return official;
    }
    return lowerLiteralKey(node, lower);
  }
  for (const st of statements.slice(0, -1)) {
    if (!ts.isVariableStatement(st)
        || ![ts.NodeFlags.Const, ts.NodeFlags.Let].includes(st.declarationList.flags & ts.NodeFlags.BlockScoped)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:248:115"); }
    for (const declaration of st.declarationList.declarations) {
      if (ts.isObjectBindingPattern(declaration.name) && declaration.initializer) {
        const base = lowerExpression(declaration.initializer, sf, lowerProjectionExtension);
        const members = declaration.name.elements;
        if (members.length && (base.op === 'read' || panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:255:54")) && members.every(member => {
          const field = member.propertyName ?? member.name;
          return !member.dotDotDotToken && !member.initializer && ts.isIdentifier(member.name)
            && (ts.isIdentifier(field) || panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:258:43"));
        })) {
          const path = base.target ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:260:39");
          for (const member of members) {
            const field = member.propertyName ?? member.name;
            locals.push({name: member.name.text, value: {op: 'read', target: [...path, field.text]}});
          }
          continue;
        }
      }
      if (!ts.isIdentifier(declaration.name) || !declaration.initializer) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:268:75"); }
      // Only already acquired local values participate. A same-spelled
      // identifier from another scope or a state-derived key is not a proof.
      const key = knownStateKey(declaration.initializer);
      if (key !== undefined) literalKeys.set(declaration, key);
      locals.push({name: declaration.name.text, value: lowerExpression(declaration.initializer, sf, lowerProjectionExtension)});
    }
  }
  const declared = fn.type && checker.getTypeAtLocation(fn.type);
  const alternatives = declared?.isUnion() ? declared.types.map(type => {
    if (type.flags & ts.TypeFlags.NumberLike) return 'number';
    if (type.flags & ts.TypeFlags.StringLike) return 'text';
    if (type.flags & ts.TypeFlags.BooleanLike) return 'bool';
  }) : [];
  const domains = alternatives.every(Boolean) ? [...new Set(alternatives)].sort() : panic.unexpected("[盲点暴力改写] JSB module-projection:341:83:341:87");
  return { function: `${modulePath}#${entryName}`, prop, states, locals, domains,
    excerpt: sf.text.slice(fn.getStart(sf), fn.body.getStart(sf)).trimEnd(),
    recordResult: () => projectionRecordResult(checker.getTypeAtLocation(fn.type ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-projection.mjs:276:85")),
      checker, returned.expression),
    expression: lowerExpression(returned.expression, sf, lowerProjectionExtension) };
}
