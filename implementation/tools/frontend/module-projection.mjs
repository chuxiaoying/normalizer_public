import { panic } from '../diagnostics/internal.mjs';
// Prepared module declarations supply the public identity of a component prop
// and the types of its instance state. Initial values describe field types only.
import ts from 'typescript';
import { definedModuleExport, isLocalExportList, isNullableTextType, lowerExpression, parseSourceModule, unreferencedName, unwrapParens } from './source-syntax.mjs';
import { checkedTypeScript } from './typed-module.mjs';
import { localDirectives } from './local-directives.mjs';
import { isOfficialNamespaceImport } from './standard-library.mjs';

function fail(detail) {
  throw new Error(`SCENARIO_MODULE_INPUT: ${detail}`);
}

export function closedErrorDeclaration(declared, checker, sf) {
  if (!declared || declared.getSourceFile() !== sf || !ts.isClassDeclaration(declared)
      || declared.members.length || declared.modifiers?.some(ts.isDecorator)) return false;
  const heritage = declared.heritageClauses?.flatMap(clause => clause.types) ?? [];
  return heritage.length === 1 && heritage[0].expression.getText() === 'Error'
    && checker.getSymbolAtLocation(heritage[0].expression)?.declarations?.every(
      declaration => declaration.getSourceFile().isDeclarationFile);
}

export function rejectionNames(method, checker, sf, reject = fail) {
  const names = [];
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
    if (!name || names.includes(name)) reject('external method requires explicit, nonduplicate @N rejects ErrorType tags');
    const declared = checker.resolveName(name, method, ts.SymbolFlags.Value, false)?.valueDeclaration;
    if (!declared && name === 'ExternalFailure') {
      names.push(name);
      continue;
    }
    if (!closedErrorDeclaration(declared, checker, sf)) {
      reject('unresolved project exception declaration ' + name);
    }
    names.push(name);
  }
  return names;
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
      fail('@entryState requires a closed record type without alternate shapes or index signatures');
    }
    const properties = new Map(type.getProperties().map(property => [property.getName(), property]));
    const fields = Object.create(null);
    for (const property of node.properties) {
      // A quoted identifier names the same field; arbitrary keys still need
      // an agreed PERS path contract and are outside this admission change.
      const name = ts.isPropertyAssignment(property)
        && (ts.isIdentifier(property.name)
          || (ts.isStringLiteral(property.name) && ts.isIdentifierText(property.name.text, ts.ScriptTarget.ES2022)))
        ? property.name.text : undefined;
      if (name === undefined || name === '__proto__' || Object.hasOwn(fields, name)) {
        fail('@entryState requires a plain data record with distinct named properties');
      }
      const field = properties.get(name);
      if (!field || field.flags & ts.SymbolFlags.Optional) fail(`${originPath}: @entryState requires a declared, present state field for ${name}`);
      fields[name] = literalShape(property.initializer,
        checker.getTypeOfSymbolAtLocation(field, property.name), checker, originPath);
    }
    if (properties.size !== Object.keys(fields).length) {
      const root = ts.findAncestor(node, ts.isVariableDeclaration);
      const onlyOptional = [...properties].every(([key, field]) => Object.hasOwn(fields, key)
        || field.flags & ts.SymbolFlags.Optional);
      if (!onlyOptional || !unreferencedName(root.name, node.getSourceFile()))
        fail('@entryState record does not match its declared fields');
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
  fail('state field requires a plain initializer with a supported declared value type');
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
    if (markers.has(marker[1])) reject('duplicate @N marker: ' + marker[1]);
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
  else Object.assign(observed, type);
}

const primitiveLiterals = new Set([ts.SyntaxKind.NumericLiteral, ts.SyntaxKind.StringLiteral,
  ts.SyntaxKind.NoSubstitutionTemplateLiteral, ts.SyntaxKind.TrueKeyword, ts.SyntaxKind.FalseKeyword,
  ts.SyntaxKind.NullKeyword]);

function unusedPrimitive(declaration, sf) {
  return ts.isIdentifier(declaration.name) && primitiveLiterals.has(declaration.initializer?.kind)
    && unreferencedName(declaration.name, sf);
}

function projectionRecordResult(type, checker, location) {
  const types = Object.create(null);
  const declaredTypes = new Map();
  const source = location.getSourceFile();
  const identifier = name => ts.isIdentifierText(name, ts.ScriptTarget.ES2022);

  function fieldType(field) {
    if (isNullableTextType(field)) return 'text?';
    const alternatives = field.isUnion() ? field.types : [field];
    for (const [flag, domain] of [[ts.TypeFlags.NumberLike, 'number'],
      [ts.TypeFlags.BooleanLike, 'bool'], [ts.TypeFlags.StringLike, 'text']]) {
      if (alternatives.every(member => member.flags & flag)) return domain;
    }
    return recordType(field);
  }

  function recordType(record) {
    const symbol = record.aliasSymbol ?? record.getSymbol();
    const name = symbol?.name;
    const properties = checker.getPropertiesOfType(record);
    if (!(record.flags & ts.TypeFlags.Object) || !name || !identifier(name)
        || !symbol.declarations?.every(part => part.getSourceFile() === source
          && (ts.isTypeAliasDeclaration(part) || ts.isInterfaceDeclaration(part)))
        || checker.getIndexInfosOfType(record).length || !properties.length) {
      fail('projection record result requires a named, closed record type in the prepared module');
    }
    if (declaredTypes.has(name)) {
      if (declaredTypes.get(name) !== record) fail('projection record type has multiple layouts: ' + name);
      return name;
    }
    declaredTypes.set(name, record);
    const fields = Object.create(null);
    types[name] = {fields};
    for (const property of properties) {
      const field = property.getName();
      if (property.flags & ts.SymbolFlags.Optional || !identifier(field)
          || !property.declarations?.every(ts.isPropertySignature)) {
        fail('projection record result requires plain, present fields');
      }
      fields[field] = fieldType(checker.getTypeOfSymbolAtLocation(property, location));
    }
    return name;
  }

  const name = recordType(type);
  return {name, types};
}

export function readModuleProjection(modulePath, source, entryName) {
  const sf = parseSourceModule(modulePath, source);
  const states = new Map();
  const fn = definedModuleExport(sf, entryName, fail);
  const usesStandard = sf.statements.some(isOfficialNamespaceImport);
  const checker = checkedTypeScript(modulePath, sf, fail, {allowOfficial: usesStandard});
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
      fail('component projection cannot skip executable module initialization');
    }
    if (!ts.isVariableStatement(statement) || markers.size !== 1) fail('@N entryState only marks one state declaration');
    const decl = singleAnnotatedBinding(statement, '@N entryState must mark one named binding');
    if (unusedPrimitive(decl, sf)) continue;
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
  function lowerLiteralKey(node, lower) {
    if (!ts.isElementAccessExpression(node) || node.questionDotToken) return;
    const binding = checker.getSymbolAtLocation(unwrapParens(node.argumentExpression))?.valueDeclaration;
    const key = literalKeys.get(binding);
    if (key === undefined) return;
    const base = lower(node.expression);
    if (base.op === 'read' || base.op === 'var') {
      return {op: 'read', target: [...(base.target ?? [base.name]), key]};
    }
  }
  for (const st of statements.slice(0, -1)) {
    if (!ts.isVariableStatement(st)
        || ![ts.NodeFlags.Const, ts.NodeFlags.Let].includes(st.declarationList.flags & ts.NodeFlags.BlockScoped)) {
      fail('only initialized let or const bindings may precede a component projection return');
    }
    for (const declaration of st.declarationList.declarations) {
      if (ts.isObjectBindingPattern(declaration.name) && declaration.initializer) {
        const base = lowerExpression(declaration.initializer, sf, lowerLiteralKey);
        const members = declaration.name.elements;
        if (members.length && (base.op === 'read' || base.op === 'var') && members.every(member => {
          const field = member.propertyName ?? member.name;
          return !member.dotDotDotToken && !member.initializer && ts.isIdentifier(member.name)
            && (ts.isIdentifier(field) || ts.isStringLiteral(field));
        })) {
          const path = base.target ?? [base.name];
          for (const member of members) {
            const field = member.propertyName ?? member.name;
            locals.push({name: member.name.text, value: {op: 'read', target: [...path, field.text]}});
          }
          continue;
        }
      }
      if (!ts.isIdentifier(declaration.name) || !declaration.initializer) fail('projection local requires a named initializer');
      const initial = unwrapParens(declaration.initializer);
      if (ts.isStringLiteral(initial)) literalKeys.set(declaration, initial.text);
      locals.push({name: declaration.name.text, value: lowerExpression(declaration.initializer, sf, lowerLiteralKey)});
    }
  }
  return { function: `${modulePath}#${entryName}`, prop, states, locals,
    excerpt: sf.text.slice(fn.getStart(sf), fn.body.getStart(sf)).trimEnd(),
    recordResult: () => projectionRecordResult(checker.getTypeAtLocation(fn.type ?? returned.expression),
      checker, returned.expression),
    expression: lowerExpression(returned.expression, sf, lowerLiteralKey) };
}
