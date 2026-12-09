import { panic } from "../diagnostics/internal.mjs";
// The adapter owns this declaration. Source and dependencies cannot impersonate it.
import ts from 'typescript';
import { expectCondition } from '../diagnostics/internal.mjs';
import { exactIntegerLiteral, expandLiteralArguments, unwrapParens } from './source-syntax.mjs';

const specifier = '@normalizer/stdlib';
export const officialModulePath = '/__normalizer_builtin__/stdlib.d.ts';
const declarations = `
export function trim(value: string): string;
export function trim(value: string | null): string | null;
export function defaultIfBlank(value: string | null, fallback: string): string;
export function currentTimeMillis(): number;
export function multiply(left: number, right: number): number;
export function min(left: number, right: number): number;
export function max(left: number, right: number): number;
export function length(sequence: readonly unknown[]): number;
export function vectorConcat(left: readonly number[], right: readonly number[]): readonly number[];
export function vectorAt(vector: readonly number[], index: number): number;
export function vectorEvery(vector: readonly number[], predicate: (value: number, index: number) => boolean): boolean;
export function sameNumber(left: number, right: number): boolean;
export const HALF_UP: "HALF_UP";
export const HALF_EVEN: "HALF_EVEN";
export function round(value: number, scale: number, mode: typeof HALF_UP | typeof HALF_EVEN): number;
`;
export function officialDeclaration() {
  return ts.createSourceFile(officialModulePath, declarations, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
}

export function isOfficialModuleImport(node) {
  return ts.isImportDeclaration(node) && ts.isStringLiteral(node.moduleSpecifier)
    && node.moduleSpecifier.text === specifier;
}

export const invalidOfficialImport = 'official @normalizer/stdlib operations require a namespace import';

export function isOfficialNamespaceImport(node) {
  if (!isOfficialModuleImport(node) || node.attributes) return false;
  const clause = node.importClause;
  return !!clause && !clause.isTypeOnly && !clause.name
    && !!clause.namedBindings && ts.isNamespaceImport(clause.namedBindings);
}

export function hasLocalDirectiveNamespace(checker, location) {
  const symbol = checker?.resolveName('N', location, ts.SymbolFlags.Value | ts.SymbolFlags.Alias, false);
  const declaration = symbol?.valueDeclaration ?? symbol?.declarations?.[0];
  return !!declaration && ts.isNamespaceImport(declaration)
    && isOfficialNamespaceImport(declaration.parent.parent);
}

export function standardCalls(checker, fail) {
  return (node, lower, lowerVectorEvery, {standaloneValues = false} = {}) => {
    if (!ts.isCallExpression(node) || !ts.isPropertyAccessExpression(node.expression)) return;
    const callee = node.expression;
    if (!ts.isIdentifier(callee.expression)) return;
    if (!isOfficialReceiver(checker, callee.expression)) return;
    const signature = checker.getResolvedSignature(node)?.getDeclaration();
    expectCondition(node.typeArguments == null, 'unexpected type arguments on official namespace call');
    const args = expandLiteralArguments(node.arguments);
    if (signature?.getSourceFile().fileName !== officialModulePath
        || node.questionDotToken || callee.questionDotToken
        || args.some(ts.isSpreadElement) || args.length !== signature.parameters.length) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standard-library.mjs:49:90"); }
    if (callee.name.text === 'length') {
      const sequence = unwrapParens(args[0]);
      const source = ts.isAssertionExpression(sequence) && ts.isConstTypeReference(sequence.type)
        ? unwrapParens(sequence.expression) : sequence;
      const type = checker.getTypeAtLocation(sequence);
      const numericVector = checker.isArrayType(type)
        && checker.getTypeArguments(type)[0]?.flags === ts.TypeFlags.Number;
      let fixedLength;
      if (ts.isArrayLiteralExpression(source)) {
        if (source.elements.some(ts.isOmittedExpression))
          fail('N.length requires a dense sequence, not a sparse array');
        if (!source.elements.some(ts.isSpreadElement)) fixedLength = source.elements.length;
        else if (!numericVector) fail('N.length of a non-numeric tuple spread is not yet supported');
      }
      if (fixedLength === undefined && checker.isTupleType(type)
          && type.target.elementFlags.every(flags => flags === ts.ElementFlags.Required)) {
        fixedLength = type.target.fixedLength;
      }
      if (fixedLength === undefined && !numericVector)
        fail('N.length is not yet supported for sequences without a proved fixed tuple shape or numeric vector domain');
      return {op: 'official-call', name: 'length', args: [lower(args[0])], fixedLength};
    }
    if (callee.name.text === 'min' || callee.name.text === 'max') {
      if (!standaloneValues) fail('integer extrema require a standalone expression producer');
      if (!args.every(argument => provesExactInteger(argument, checker)))
        fail('N.' + callee.name.text + ' requires two operands proved to be exact integers');
      return {op: 'official-call', name: callee.name.text, args: args.map(lower)};
    }
    if (callee.name.text === 'round') {
      const mode = unwrapParens(args[2]);
      const name = ts.isPropertyAccessExpression(mode) && !mode.questionDotToken && mode.name.text;
      if (!['HALF_UP', 'HALF_EVEN'].includes(name)
          || !checker.getSymbolAtLocation(mode.name)?.declarations?.some(
            member => member.getSourceFile().fileName === officialModulePath)
          || !isOfficialReceiver(checker, mode.expression)) {
        fail('N.round requires an explicit official N.HALF_UP or N.HALF_EVEN mode');
      }
      return {op: 'official-call', name: 'round', args: [lower(args[0])],
        scale: roundScale(args[1], checker, lower, fail), mode: name};
    }
    if (callee.name.text === 'vectorConcat' || callee.name.text === 'vectorAt') {
      const operation = callee.name.text;
      if (!standaloneValues) fail(operation + ' requires a standalone numeric vector expression producer');
      if (operation === 'vectorAt' && !provesExactInteger(args[1], checker))
        fail('N.vectorAt requires an index proved to be an exact integer');
      const vectorArgs = operation === 'vectorAt' ? args.slice(0, 1) : args;
      const tupleLengths = vectorArgs.map(argument => {
        const node = unwrapParens(argument);
        const source = ts.isAssertionExpression(node) && ts.isConstTypeReference(node.type)
          ? unwrapParens(node.expression) : node;
        if (ts.isArrayLiteralExpression(source) && source.elements.some(ts.isOmittedExpression))
          fail('N.' + operation + ' requires dense vectors, not sparse arrays');
        const type = checker.getTypeAtLocation(node);
        if (!checker.isTupleType(type)) return undefined;
        const elements = checker.getTypeArguments(type);
        if (!type.target.elementFlags.every(flags => flags === ts.ElementFlags.Required)
            || !elements.every(element => element.flags & ts.TypeFlags.NumberLike))
          fail('N.' + operation + ' requires a fixed tuple of present numeric elements or a dense numeric vector');
        return elements.length;
      });
      return {op: 'official-call', name: operation, args: args.map(lower), tupleLengths};
    }
    if (callee.name.text === 'vectorEvery') {
      if (!lowerVectorEvery) fail('vectorEvery requires a numeric vector expression producer');
      return lowerVectorEvery(args[0], args[1], lower);
    }
    return {op: 'official-call', name: callee.name.text, args: args.map(lower)};
  };
}

function isOfficialReceiver(checker, node) {
  if (!ts.isIdentifier(node)) return false;
  const symbol = checker.getSymbolAtLocation(node);
  const declaration = symbol?.valueDeclaration ?? symbol?.declarations?.[0];
  return !!declaration && ts.isNamespaceImport(declaration)
    && isOfficialNamespaceImport(declaration.parent.parent);
}

// This checks provenance only; evaluation still lowers the original
// expression. In particular, a const reference must not repeat an acquisition.
function provesExactInteger(expression, checker, bindings = new Set()) {
  const node = unwrapParens(expression);
  if (exactIntegerLiteral(node, node.getSourceFile()) !== undefined) return true;
  if (ts.isIdentifier(node)) {
    const declaration = checker.getSymbolAtLocation(node)?.valueDeclaration;
    if (!declaration || !ts.isVariableDeclaration(declaration) || !declaration.initializer
        || !(declaration.parent.flags & ts.NodeFlags.Const) || bindings.has(declaration)) return false;
    return provesExactInteger(declaration.initializer, checker, new Set([...bindings, declaration]));
  }
  if (ts.isConditionalExpression(node)) {
    return Boolean(checker.getTypeAtLocation(node.condition).flags & ts.TypeFlags.BooleanLike)
      && provesExactInteger(node.whenTrue, checker, bindings)
      && provesExactInteger(node.whenFalse, checker, bindings);
  }
  if (ts.isCallExpression(node) && !node.questionDotToken && ts.isPropertyAccessExpression(node.expression)
      && !node.expression.questionDotToken && isOfficialReceiver(checker, node.expression.expression)
      && checker.getResolvedSignature(node)?.getDeclaration()?.getSourceFile().fileName === officialModulePath) {
    const name = node.expression.name.text;
    return name === 'currentTimeMillis' || name === 'length'
      || (name === 'min' || name === 'max')
        && expandLiteralArguments(node.arguments).every(argument => provesExactInteger(argument, checker, bindings));
  }
  return false;
}

// TS number alone does not prove an integer. Use the exact source token,
// a const bound to such a token, or a conditional whose two values qualify.
function roundScale(expression, checker, lower, fail) {
  const node = unwrapParens(expression);
  const integer = exactIntegerLiteral(node, node.getSourceFile());
  if (integer !== undefined) return {integer};
  if (ts.isIdentifier(node)) {
    const declaration = checker.getSymbolAtLocation(node)?.valueDeclaration;
    if (declaration && ts.isVariableDeclaration(declaration)
        && (declaration.parent.flags & ts.NodeFlags.Const) && declaration.initializer) {
      const token = exactIntegerLiteral(declaration.initializer, declaration.getSourceFile());
      if (token !== undefined) return {integer: token};
    }
  }
  if (ts.isConditionalExpression(node) && (checker.getTypeAtLocation(node.condition).flags & ts.TypeFlags.BooleanLike)) {
    return {condition: lower(node.condition),
      yes: roundScale(node.whenTrue, checker, lower, fail),
      no: roundScale(node.whenFalse, checker, lower, fail)};
  }
  fail('N.round requires a scale proved to be an exact integer');
}

export function lowerRoundScale(scale, lower) {
  if (scale.integer !== undefined) return {op: 'const', type: 'number', value: scale.integer};
  return {op: 'if', cond: lower(scale.condition),
    then: lowerRoundScale(scale.yes, lower), else: lowerRoundScale(scale.no, lower)};
}
