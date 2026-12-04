import { panic } from "../diagnostics/internal.mjs";
// A finite module-startup proof for explicitly exported literal receivers.
// Preserve which literal provided `this`; never detach the method or infer
// the receiver from a matching property name on a different declaration.
import ts from 'typescript';
import { unwrapParens } from './source-syntax.mjs';

function objectLiteral(declaration) {
  const init = declaration.initializer && unwrapParens(declaration.initializer);
  if (!init) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-receiver.mjs:9:14"); }
  const value = ts.isAssertionExpression(init) && ts.isConstTypeReference(init.type)
    ? unwrapParens(init.expression) : init;
  return ts.isObjectLiteralExpression(value) ? value : undefined;
}

export function closedReceiver(sf, entry, fail, {linked = false} = {}) {
  const names = entry.split('.');
  if (names.length !== 2) fail('object entry needs one exported receiver and one method: ' + entry);
  const [receiver, member] = names;
  let chosen;
  const assembly = [];
  const assembledFields = new Map();
  for (const declaration of sf.statements) {
    if (linked && ts.isImportDeclaration(declaration)) continue; // Already resolved in the checked graph.
    if (ts.isFunctionDeclaration(declaration) || ts.isTypeAliasDeclaration(declaration)
        || ts.isInterfaceDeclaration(declaration)) continue;
    const statements = ts.isVariableStatement(declaration) &&
      declaration.modifiers?.some(modifier => modifier.kind === ts.SyntaxKind.ExportKeyword) &&
      declaration.declarationList.flags & ts.NodeFlags.Const && declaration.declarationList.declarations;
    if (!statements || statements.length !== 1) fail('object entry requires closed literal module assembly');
    const [variable] = statements;
    const literal = ts.isIdentifier(variable.name) && objectLiteral(variable);
    if (!literal && ts.isIdentifier(variable.name) && variable.name.text !== receiver && variable.initializer) {
      assembly.push(variable.initializer);
      continue;
    }
    if (!literal) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-receiver.mjs:36:19"); }
    const fields = new Map(), methods = new Map(), getters = new Map(), used = new Set();
    for (const property of literal.properties) {
      // An identifier and its quoted spelling name the same static member.
      const name = property.name && (ts.isIdentifier(property.name) || ts.isStringLiteral(property.name))
        ? property.name.text
        : property.name && ts.isComputedPropertyName(property.name) && ts.isStringLiteral(property.name.expression)
          ? property.name.expression.text : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-receiver.mjs:43:45");
      if (name === undefined || name === '__proto__' || used.has(name)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-receiver.mjs:44:73"); }
      used.add(name);
      if (ts.isMethodDeclaration(property) && property.body && !property.asteriskToken
          && !property.modifiers?.some(modifier => modifier.kind !== ts.SyntaxKind.AsyncKeyword)) {
        methods.set(name, property);
      } else if (ts.isGetAccessorDeclaration(property) && property.body
          && !property.parameters.length && !((property.modifiers) == null ? undefined : panic.unexpected("coverage blind spot: d299060b0:tools/frontend/module-receiver.mjs:51:64"))) {
        getters.set(name, property);
      } else if (ts.isPropertyAssignment(property)) {
        const initializer = unwrapParens(property.initializer);
        fields.set(name, initializer);
        assembly.push(initializer);
      } else { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-receiver.mjs:58:14"); }
    }
    assembledFields.set(variable, fields);
    if (variable.name.text === receiver) chosen = {fields, methods, getters};
  }
  if (!chosen) fail('entry receiver is not an exported const object: ' + receiver);
  const fn = chosen.methods.get(member);
  if (!fn) fail('entry method is not declared on its exported receiver: ' + entry);
  return {fn, fields: chosen.fields, getters: chosen.getters, assembly, assembledFields};
}
