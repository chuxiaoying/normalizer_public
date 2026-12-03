// The adapter owns this declaration. Source and dependencies cannot impersonate it.
import ts from 'typescript';
import { expectCondition } from '../diagnostics/internal.mjs';
import { unwrapParens } from './source-syntax.mjs';

const specifier = '@normalizer/stdlib';
export const officialModulePath = '/__normalizer_builtin__/stdlib.d.ts';
const declarations = `
export function trim(value: string): string;
export function trim(value: string | null): string | null;
export function defaultIfBlank(value: string | null, fallback: string): string;
export function currentTimeMillis(): number;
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

function expandLiteralArguments(nodes) {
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

export function standardCalls(checker, fail) {
  return (node, lower) => {
    if (!ts.isCallExpression(node) || !ts.isPropertyAccessExpression(node.expression)) return;
    const callee = node.expression;
    if (!ts.isIdentifier(callee.expression)) return;
    const symbol = checker.getSymbolAtLocation(callee.expression);
    const declaration = symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    if (!declaration || !ts.isNamespaceImport(declaration)
        || !isOfficialNamespaceImport(declaration.parent.parent)) {
      if (callee.expression.text === 'N') fail('N call does not bind to the official @normalizer/stdlib namespace');
      return;
    }
    const signature = checker.getResolvedSignature(node)?.getDeclaration();
    expectCondition(node.typeArguments == null, 'unexpected type arguments on official namespace call');
    const args = expandLiteralArguments(node.arguments);
    if (signature?.getSourceFile().fileName !== officialModulePath
        || node.questionDotToken || callee.questionDotToken
        || args.some(ts.isSpreadElement) || args.length !== signature.parameters.length) {
      fail('unsupported official @normalizer/stdlib member call');
    }
    return {op: 'official-call', name: callee.name.text, args: args.map(lower)};
  };
}
