import { DiagnosticFailure, expectCondition, panic } from '../diagnostics/internal.mjs';
// JavaScript/TypeScript syntax front-end. It lowers a deliberately explicit
// event subset to the language-neutral IR; it does not execute code or infer
// framework/template semantics.
import ts from 'typescript';
import { rejectCompilerDiagnostic } from './ts-diagnostics.mjs';

export function parseSourceModule(file, text, label) {
  const sf = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  if (sf.parseDiagnostics.length) {
    rejectCompilerDiagnostic(sf.parseDiagnostics[0], {syntax: true, label});
  }
  return sf;
}

// Read the checked TypeScript text/null domain independent of its source
// union spelling or a local alias. This is type evidence, never a value read.
export function isNullableTextType(type) {
  return type.isUnion() && type.types.length === 2
    && type.types.some(member => member.flags & ts.TypeFlags.Null)
    && type.types.some(member => member.flags & ts.TypeFlags.String);
}

export const isLocalExportList = node => ts.isExportDeclaration(node) && !node.moduleSpecifier
  && !node.attributes && node.exportClause && ts.isNamedExports(node.exportClause);

// Only prove absence. Matching by spelling conservatively counts shadows and shorthand uses.
export function unreferencedName(name, sf) {
  function mentions(node) {
    return ts.isIdentifier(node) && node !== name && node.text === name.text
      || ts.forEachChild(node, mentions);
  }
  return !ts.forEachChild(sf, mentions);
}

export function definedModuleExport(sf, entry, fail) {
  const declarations = new Set();
  const functions = sf.statements.filter(ts.isFunctionDeclaration);
  for (const node of functions) {
    const modifiers = node.modifiers ?? [];
    if (!modifiers.some(modifier => modifier.kind === ts.SyntaxKind.ExportKeyword)) continue;
    const exportedName = modifiers.some(modifier => modifier.kind === ts.SyntaxKind.DefaultKeyword)
      ? 'default' : node.name?.text;
    if (exportedName === entry) declarations.add(node);
  }
  for (const statement of sf.statements) {
    if (!isLocalExportList(statement) || statement.isTypeOnly) continue;
    for (const specifier of statement.exportClause.elements) {
      if (specifier.isTypeOnly || specifier.name.text !== entry) continue;
      const local = (specifier.propertyName ?? specifier.name).text;
      for (const node of functions) if (node.name?.text === local) declarations.add(node);
    }
  }
  const [fn] = declarations;
  if (declarations.size !== 1 || !fn.body) fail('expected one defined exported function: ' + entry);
  return fn;
}

const BINARY = new Map([
  [ts.SyntaxKind.PlusToken, '+'], [ts.SyntaxKind.MinusToken, '-'], [ts.SyntaxKind.AsteriskToken, '*'],
  [ts.SyntaxKind.GreaterThanToken, '>'], [ts.SyntaxKind.LessThanToken, '<'],
  [ts.SyntaxKind.GreaterThanEqualsToken, '>='], [ts.SyntaxKind.LessThanEqualsToken, '<='],
  [ts.SyntaxKind.EqualsEqualsEqualsToken, '==='], [ts.SyntaxKind.ExclamationEqualsEqualsToken, '!=='],
  [ts.SyntaxKind.AmpersandAmpersandToken, '&&'], [ts.SyntaxKind.BarBarToken, '||'],
  [ts.SyntaxKind.QuestionQuestionToken, '??'],
]);

export function unwrapParens(node) {
  while (ts.isParenthesizedExpression(node)) node = node.expression;
  return node;
}

export function expandLiteralArguments(nodes) {
  return nodes.flatMap(argument => {
    if (ts.isSpreadElement(argument)) {
      let tuple = unwrapParens(argument.expression);
      while (ts.isSatisfiesExpression(tuple) || ts.isAssertionExpression(tuple) && ts.isConstTypeReference(tuple.type)) {
        tuple = unwrapParens(tuple.expression);
      }
      // A fresh, dense literal can pass its operands in construction order.
      if (ts.isArrayLiteralExpression(tuple) && !tuple.elements.some(ts.isOmittedExpression)) {
        return expandLiteralArguments(tuple.elements);
      }
    }
    return [argument];
  });
}

// The parser value of a NumericLiteral is already converted to IEEE-754.
// Read the token spelling instead; a decimal fraction cannot masquerade
// as an integer after host rounding.
export function exactIntegerLiteral(node, sf) {
  node = unwrapParens(node);
  let negative = false;
  if (ts.isPrefixUnaryExpression(node)
      && [ts.SyntaxKind.MinusToken, ts.SyntaxKind.PlusToken].includes(node.operator)) {
    negative = node.operator === ts.SyntaxKind.MinusToken;
    node = unwrapParens(node.operand);
  }
  if (!ts.isNumericLiteral(node)) return undefined;
  const text = node.getText(sf).replaceAll('_', '');
  let value;
  if (/^0(?:[xX][\da-fA-F]+|[oO][0-7]+|[bB][01]+)$/.test(text)) {
    value = BigInt(text);
  } else {
    const parts = /^(\d*)(?:\.(\d*))?(?:[eE]([+-]?\d+))?$/.exec(text);
    if (!parts) panic.unexpected('the checked TypeScript AST has a nonnumeric numeric literal');
    const [, whole, fraction = '', exponent = '0'] = parts;
    const digits = (whole + fraction).replace(/^0+/, '');
    if (!digits) return '0';
    const radix = BigInt(exponent) - BigInt(fraction.length);
    if (radix < 0n) {
      const trailingZeroes = digits.length - digits.replace(/0+$/, '').length;
      const trimmed = -radix;
      if (trimmed > BigInt(trailingZeroes)) return undefined;
      value = BigInt(digits.slice(0, digits.length - Number(trimmed)));
    } else {
      if (radix > 1_000_000n) panic.capacity('exact integer expansion budget exceeded');
      value = BigInt(digits + '0'.repeat(Number(radix)));
    }
  }
  return (negative ? -value : value).toString();
}

// Preserve fractional source spelling as exact decimal digits and a power
// of ten. No machine-number rounding or application arithmetic happens here.
export function exactDecimalToken(node, sf) {
  node = unwrapParens(node);
  let negative = false;
  if (ts.isPrefixUnaryExpression(node)
      && [ts.SyntaxKind.MinusToken, ts.SyntaxKind.PlusToken].includes(node.operator)) {
    negative = node.operator === ts.SyntaxKind.MinusToken;
    node = unwrapParens(node.operand);
  }
  if (!ts.isNumericLiteral(node)) return undefined;
  const token = node.getText(sf).replaceAll('_', '');
  const parts = /^(\d*)(?:\.(\d*))?(?:[eE]([+-]?\d+))?$/.exec(token);
  if (!parts) panic.unexpected('integer literal lowering must handle nondecimal numeric literals first');
  const [, whole, fraction = '', exponent = '0'] = parts;
  const power = BigInt(exponent) - BigInt(fraction.length);
  if (power < -1_000_000n || power > 1_000_000n)
    panic.capacity('exact decimal literal expansion budget exceeded');
  const digits = (whole + fraction).replace(/^0+/, '');
  if (!digits) panic.unexpected('integer literal lowering must handle a zero coefficient first');
  return {digits, power: Number(power), negative};
}

// A source class or local binding with the same spelling is not a
// platform constructor. The checked project owns declaration provenance.
export function nativeCoreIdentifier(node, checker) {
  if (!ts.isIdentifier(node) || !checker) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/source-syntax.mjs:151:43"); }
  const declarations = checker.getSymbolAtLocation(node)?.declarations;
  return declarations?.length > 0 && declarations.every(declaration => declaration.getSourceFile().hasNoDefaultLib);
}

const nativeTextErrorNames = new Set(['Error', 'TypeError']);

export function transparentNativeTextErrorClass(declaration, checker) {
  if (!ts.isClassDeclaration(declaration) || !declaration.name
      || declaration.modifiers?.some(modifier => modifier.kind !== ts.SyntaxKind.ExportKeyword)
      || (declaration.typeParameters == null ? undefined : panic.unexpected("[盲点暴力改写] JSB source-syntax:161:remaining"))
      || declaration.members.length || declaration.heritageClauses?.length !== 1) return false;
  const [clause] = declaration.heritageClauses;
  if (clause.token !== ts.SyntaxKind.ExtendsKeyword || clause.types.length !== 1) panic.unexpected("[盲点暴力改写] JSB source-syntax:164:83:164:96");
  const [base] = clause.types;
  return !(base.typeArguments == null ? undefined : panic.unexpected("[盲点暴力改写] JSB source-syntax:166:remaining")) && ts.isIdentifier(base.expression)
    && nativeTextErrorNames.has(base.expression.text) && nativeCoreIdentifier(base.expression, checker);
}

function isNativeUndefined(node, checker) {
  if (!checker || !ts.isIdentifier(node) || node.text !== 'undefined') return false;
  const native = checker.resolveName('undefined', undefined, ts.SymbolFlags.Value, false);
  return native !== undefined && checker.getSymbolAtLocation(node) === native;
}

export function nativeTextErrorConstructor(expression, checker) {
  if (!expression) panic.unexpected('a checked throw statement must contain an expression');
  const thrown = unwrapParens(expression);
  if (!ts.isNewExpression(thrown)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/source-syntax.mjs:159:36"); }
  const constructor = unwrapParens(thrown.expression);
  let name;
  if (ts.isPropertyAccessExpression(constructor) || ts.isElementAccessExpression(constructor)) {
    const receiver = unwrapParens(constructor.expression);
    const globalObject = checker.resolveName('globalThis', undefined, ts.SymbolFlags.Value, false);
    if (!globalObject || !ts.isIdentifier(receiver) || checker.getSymbolAtLocation(receiver) !== globalObject) panic.unexpected("[盲点暴力改写] JSB source-syntax:185:112:185:119");
    if (ts.isPropertyAccessExpression(constructor)) {
      name = constructor.name.text;
    } else {
      const key = unwrapParens(constructor.argumentExpression);
      if (!ts.isStringLiteral(key)) panic.unexpected("[盲点暴力改写] JSB source-syntax:190:37:190:44");
      name = key.text;
    }
    if (!nativeTextErrorNames.has(name)) panic.unexpected("[盲点暴力改写] JSB source-syntax:193:42:193:49");
    const declarations = checker.getPropertyOfType(checker.getTypeAtLocation(receiver), name)?.declarations;
    if (!declarations?.length || !declarations.every(declaration => declaration.getSourceFile().hasNoDefaultLib)) panic.unexpected("[盲点暴力改写] JSB source-syntax:195:115:195:122");
  } else {
    if (!ts.isIdentifier(constructor)) panic.unexpected("[盲点暴力改写] JSB source-syntax:197:40:197:47");
    name = constructor.text;
    if (nativeCoreIdentifier(constructor, checker)) {
      if (!nativeTextErrorNames.has(name)) panic.unexpected("[盲点暴力改写] JSB source-syntax:200:44:200:51");
    } else {
      const declarations = checker.getSymbolAtLocation(constructor)?.declarations;
      if (declarations?.length !== 1 || !transparentNativeTextErrorClass(declarations[0], checker)) panic.unexpected("[盲点暴力改写] JSB source-syntax:203:101:203:108");
    }
  }
  expectCondition(thrown.typeArguments == null, 'unexpected constructor type arguments');
  if (thrown.arguments?.length === 1) return {name, message: thrown.arguments[0]};
  if (thrown.arguments?.length === 2) {
    const [message, argument] = thrown.arguments;
    const options = unwrapParens(argument);
    if (isNativeUndefined(options, checker)
        || ts.isObjectLiteralExpression(options) && options.properties.length === 0) {
      return {name, message};
    }
    if (ts.isObjectLiteralExpression(options) && options.properties.length === 1) {
      const property = options.properties[0];
      if (ts.isPropertyAssignment(property)) {
        const computed = ts.isComputedPropertyName(property.name);
        const key = computed ? unwrapParens(property.name.expression) : property.name;
        if ((ts.isStringLiteralLike(key) || !computed && ts.isIdentifier(key)) && key.text === 'cause') {
          return {name, message, cause: property.initializer};
        }
      }
    }
  }
  panic.unexpected("[盲点暴力改写] JSB source-syntax:225:remaining");
}

// JSON text consumed by the Rust bridge must be Unicode scalar text.
// Carry ill-formed source strings as their exact UTF-16 code units instead.
export function textWireValue(text) {
  for (let index = 0; index < text.length; index++) {
    const unit = text.charCodeAt(index);
    if (unit < 0xD800 || unit > 0xDFFF) continue;
    const next = text.charCodeAt(index + 1);
    if (unit < 0xDC00 && next >= 0xDC00 && next <= 0xDFFF) {
      index++;
      continue;
    }
    return Array.from({length: text.length}, (_, offset) => text.charCodeAt(offset));
  }
  return text;
}

// Module and event lowering share the same classless literal completion.
export function directThrowLiteral(expression, checker, sf) {
  const node = unwrapParens(expression);
  if (ts.isStringLiteralLike(node)) return {op: 'const', type: 'text?', value: textWireValue(node.text)};
  if (node.kind === ts.SyntaxKind.NullKeyword) return {op: 'const', type: 'text?', value: null};
  if (node.kind === ts.SyntaxKind.TrueKeyword || node.kind === ts.SyntaxKind.FalseKeyword)
    return {op: 'const', type: 'bool', value: node.kind === ts.SyntaxKind.TrueKeyword};
  if (isNativeUndefined(node, checker)) return {op: 'value.undefined'};
  const integral = exactIntegerLiteral(node, sf);
  if (integral !== undefined) return {op: 'const', type: 'number', value: integral};
  const decimal = exactDecimalToken(node, sf);
  if (decimal) return {op: 'const', type: 'decimal', value: decimal};
}

// A quoted identifier declares the same slot as its unquoted spelling.
export function plainRecordFieldName(name) {
  return ts.isIdentifier(name) || (ts.isStringLiteral(name)
    && ts.isIdentifierText(name.text, ts.ScriptTarget.ES2022)) ? name.text : undefined;
}

export function staticMemberName(node) {
  if (node.questionDotToken) panic.unexpected("coverage blind spot: frontend/source-syntax.mjs:157:30"); // Optional access is not an unconditional read.
  if (ts.isPropertyAccessExpression(node)) return node.name.text;
  if (ts.isElementAccessExpression(node) && node.argumentExpression && ts.isStringLiteral(node.argumentExpression)) {
    // A bracket string supplies one exact property key, even if it contains ".".
    return node.argumentExpression.text;
  }
}

function pathOf(node) {
  if (ts.isIdentifier(node)) return [node.text];
  if (node.kind === ts.SyntaxKind.ThisKeyword) return ['this'];
  const member = staticMemberName(node);
  if (member !== undefined) {
    const parent = pathOf(node.expression);
    if (parent) return [...parent, member];
  }
}

// Callers require an expression. Array holes remain explicit
// OmittedExpression nodes rather than fabricated value expressions.
function expr(node, sf, specialized) {
  const lower = child => expr(child, sf, specialized);
  node = unwrapParens(node);
  const result = specialized?.(node, lower);
  if (result !== undefined) return result;
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return { op: 'literal', type: 'string', value: textWireValue(node.text) };
  const number = exactIntegerLiteral(node, sf);
  if (number !== undefined) return { op: 'literal', type: 'number', value: number };
  const decimal = exactDecimalToken(node, sf);
  if (decimal !== undefined) return {op: 'literal', type: 'number', decimal};
  if (ts.isPrefixUnaryExpression(node) && node.operator === ts.SyntaxKind.ExclamationToken) {
    return { op: 'boolean-not', operand: lower(node.operand) };
  }
  if (node.kind === ts.SyntaxKind.TrueKeyword || node.kind === ts.SyntaxKind.FalseKeyword) {
    return { op: 'literal', type: 'boolean', value: node.kind === ts.SyntaxKind.TrueKeyword };
  }
  if (node.kind === ts.SyntaxKind.NullKeyword) return { op: 'literal', type: 'null', value: null };
  if (ts.isIdentifier(node)) return { op: 'var', name: node.text };
  if (ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node)) {
    const path = pathOf(node);
    if (path) return { op: 'read', target: path };
  }
  if (ts.isBinaryExpression(node)) {
    const operator = BINARY.get(node.operatorToken.kind);
    if (operator) return { op: 'binary', operator, left: lower(node.left), right: lower(node.right) };
  }
  if (ts.isArrayLiteralExpression(node)) return { op: 'array', items: node.elements.map(lower) };
  if (ts.isConditionalExpression(node)) {
    return { op: 'select', condition: lower(node.condition), whenTrue: lower(node.whenTrue), whenFalse: lower(node.whenFalse) };
  }
  return panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/source-syntax.mjs:241:10");
}

export { expr as lowerExpression };
