import { panic } from "../diagnostics/internal.mjs";
// The adapter owns this declaration. Source and dependencies cannot impersonate it.
import ts from 'typescript';
import { expectCondition } from '../diagnostics/internal.mjs';
import { expandLiteralArguments } from './source-syntax.mjs';

const specifier = '@normalizer/stdlib';
export const officialModulePath = '/__normalizer_builtin__/stdlib.d.ts';
const declarations = `
export function trim(value: string): string;
export function trim(value: string | null): string | null;
export function defaultIfBlank(value: string | null, fallback: string): string;
export function currentTimeMillis(): number;
export function vectorEvery(vector: readonly number[], predicate: (value: number, index: number) => boolean): boolean;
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
  return (node, lower, lowerVectorEvery) => {
    if (!ts.isCallExpression(node) || !ts.isPropertyAccessExpression(node.expression)) return;
    const callee = node.expression;
    if (!ts.isIdentifier(callee.expression)) return;
    const symbol = checker.getSymbolAtLocation(callee.expression);
    const declaration = symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    if (!declaration || !ts.isNamespaceImport(declaration)
        || !isOfficialNamespaceImport(declaration.parent.parent)) return;
    const signature = checker.getResolvedSignature(node)?.getDeclaration();
    expectCondition(node.typeArguments == null, 'unexpected type arguments on official namespace call');
    const args = expandLiteralArguments(node.arguments);
    if (signature?.getSourceFile().fileName !== officialModulePath
        || node.questionDotToken || callee.questionDotToken
        || args.some(ts.isSpreadElement) || args.length !== signature.parameters.length) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/standard-library.mjs:49:90"); }
    if (callee.name.text === 'vectorEvery') {
      if (!lowerVectorEvery) fail('vectorEvery requires a numeric vector expression producer');
      return lowerVectorEvery(args[0], args[1], lower);
    }
    return {op: 'official-call', name: callee.name.text, args: args.map(lower)};
  };
}
