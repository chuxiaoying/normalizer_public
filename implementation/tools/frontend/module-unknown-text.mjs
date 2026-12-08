import { panic } from '../diagnostics/internal.mjs';
// A checked native TypeScript type-test boundary. A conversion is transparent
// only when the branch already proves the same acquired native value.
import ts from 'typescript';
import {exactDecimalToken, exactIntegerLiteral, isLocalExportList, nativeCoreIdentifier, nativeTextErrorConstructor, transparentNativeTextErrorClass, textWireValue, unwrapParens} from './source-syntax.mjs';

const nativeTypeTags = new Set(['undefined', 'object', 'boolean', 'number', 'bigint', 'string', 'symbol', 'function']);

export function unknownValueModule(sf, fn, checker, allowTypeImports) {
  return sf.statements.every(statement => statement === fn
    || ts.isTypeAliasDeclaration(statement) || ts.isInterfaceDeclaration(statement)
    || isLocalExportList(statement)
    || transparentNativeTextErrorClass(statement, checker)
    || allowTypeImports && ts.isImportDeclaration(statement) && statement.importClause?.isTypeOnly);
}

// Lower a closed native decision tree, not a serialization of an application
// callback. Each return is checked at its own source position; the kernel
// re-establishes the narrowing when it enters the corresponding path.
export function nativeTextFlow(sf, fn, checker, location, allowTypeImports = false) {
  const signature = checker.getSignatureFromDeclaration(fn);
  if (!signature || !(checker.getReturnTypeOfSignature(signature).flags & ts.TypeFlags.String)
      || !unknownValueModule(sf, fn, checker, allowTypeImports) || fn.asteriskToken
      || fn.modifiers?.some(m => m.kind === ts.SyntaxKind.AsyncKeyword)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-unknown-text.mjs:23:74"); }
  const domains = fn.parameters.map(param => checker.getTypeAtLocation(param.name).flags);
  if (domains.some(flags => !(flags & (ts.TypeFlags.Unknown | ts.TypeFlags.String | ts.TypeFlags.Boolean)))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-unknown-text.mjs:25:110"); }
  const params = fn.parameters.map((param, position) => ({
    name: param.name.text, publicName: param.name.text, position,
    domain: domains[position] & ts.TypeFlags.Boolean ? 'boolean'
      : domains[position] & ts.TypeFlags.Unknown ? 'unknown' : 'string',
  }));
  const bindings = new Map(fn.parameters.map((param, i) => [checker.getSymbolAtLocation(param.name), params[i]]));
  const bound = node => node && ts.isIdentifier(node) && bindings.get(checker.getSymbolAtLocation(node));
  const locals = new Map();
  const literalCalls = new Map();
  const literal = node => ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node);
  const guardDepth = depth => {
    if (depth > 96) panic.capacity('native text decision nesting budget exceeded at ' + location, {location});
  };
  const value = (node, depth) => {
    guardDepth(depth);
    node = unwrapParens(node);
    const local = ts.isIdentifier(node) && locals.get(checker.getSymbolAtLocation(node));
    if (local) return {kind: 'binding', name: local};
    const input = bound(node);
    if (literal(node) || input) {
      const type = checker.getTypeAtLocation(node);
      if (type.isStringLiteral()) return {kind: 'literal', value: textWireValue(type.value)};
      if (input && type.flags & ts.TypeFlags.StringLike) return {kind: 'binding', name: input.name};
    }
    if (ts.isAssertionExpression(node) && node.type.kind === ts.SyntaxKind.StringKeyword)
      return value(node.expression, depth + 1);
    if (ts.isCallExpression(node) && !node.questionDotToken
        && node.arguments.length === params.length
        && checker.getResolvedSignature(node)?.declaration === fn
        && node.arguments.every(argument => literal(unwrapParens(argument)))) {
      const args = node.arguments.map(argument => textWireValue(unwrapParens(argument).text));
      const key = JSON.stringify(args);
      if (!literalCalls.has(key)) {
        // Each distinct argument tuple can add one active frame and one serialized body.
        if (literalCalls.size >= 32)
          { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-unknown-text.mjs:61:11"); }
        literalCalls.set(key, 'literal_call_' + literalCalls.size);
      }
      return {kind: 'call', target: literalCalls.get(key), args};
    }
    if (ts.isCallExpression(node) && !node.questionDotToken
        && !((node.typeArguments) == null ? undefined : panic.unexpected("coverage blind spot: d299060b0:tools/frontend/module-unknown-text.mjs:67:31")) && node.arguments.length === 1) {
      const callee = unwrapParens(node.expression);
      // Builtin String preserves an already proved native text value.
      // Its operand still has to pass the same checked text read.
      if (ts.isIdentifier(callee) && callee.text === 'String' && nativeCoreIdentifier(callee, checker))
        return value(node.arguments[0], depth + 1);
    }
    if (ts.isConditionalExpression(node)) {
      const test = unwrapParens(node.condition);
      if (ts.isBinaryExpression(test) && test.operatorToken.kind === ts.SyntaxKind.GreaterThanToken) {
        const member = unwrapParens(test.left), threshold = unwrapParens(test.right);
        if (ts.isPropertyAccessExpression(member) && !member.questionDotToken && member.name.text === 'length'
            && ts.isNumericLiteral(threshold) && threshold.text === '0') {
          const input = value(member.expression, depth + 1);
          const yes = value(node.whenTrue, depth + 1), no = value(node.whenFalse, depth + 1);
          if (input && yes && no) return {kind: 'nonempty', input, yes, no};
        }
      }
    }
    if (ts.isBinaryExpression(node) && node.operatorToken.kind === ts.SyntaxKind.PlusToken) {
      const left = value(node.left, depth + 1), right = value(node.right, depth + 1);
      if (left && right) return {kind: 'concat', left, right};
    }
  };
  const guard = expr => {
    expr = unwrapParens(expr);
    const negatedBoolean = ts.isPrefixUnaryExpression(expr) && expr.operator === ts.SyntaxKind.ExclamationToken;
    const boolean = bound(negatedBoolean ? unwrapParens(expr.operand) : expr);
    if (boolean?.domain === 'boolean')
      return {condition: {kind: 'boolean', name: boolean.name}, negate: negatedBoolean};
    if (!ts.isBinaryExpression(expr)) return;
    const operator = expr.operatorToken.kind;
    let expression = unwrapParens(expr.left), token = unwrapParens(expr.right);
    const isBooleanLiteral = node => node.kind === ts.SyntaxKind.TrueKeyword || node.kind === ts.SyntaxKind.FalseKeyword;
    if (operator === ts.SyntaxKind.EqualsEqualsEqualsToken || operator === ts.SyntaxKind.ExclamationEqualsEqualsToken) {
      const [candidate, fixed] = isBooleanLiteral(expression) ? [token, expression] : [expression, token];
      const input = bound(candidate);
      if (input?.domain === 'boolean' && isBooleanLiteral(fixed)) {
        const different = operator === ts.SyntaxKind.ExclamationEqualsEqualsToken;
        return {condition: {kind: 'boolean', name: input.name}, negate: different !== (fixed.kind === ts.SyntaxKind.FalseKeyword)};
      }
    }
    if (literal(expression)) [expression, token] = [token, expression];
    if (!literal(token)) {
      const equal = operator === ts.SyntaxKind.EqualsEqualsEqualsToken;
      const different = operator === ts.SyntaxKind.ExclamationEqualsEqualsToken;
      const first = bound(expression), second = bound(token);
      // Both operands are bound formals and already acquired. Their spelling
      // order does not change which value has an unknown or text domain.
      const [wide, text] = first?.domain === 'unknown' ? [first, second] : [second, first];
      if ((equal || different) && wide?.domain === 'unknown' && text?.domain === 'string') {
        return {condition: {kind: 'equal-text', name: wide.name, text: text.name}, negate: different};
      }
      return panic.unexpected("coverage blind spot: eb29e503a:tools/frontend/module-unknown-text.mjs:104:8");
    }
    const tag = ts.isTypeOfExpression(expression);
    const loose = operator === ts.SyntaxKind.EqualsEqualsToken || operator === ts.SyntaxKind.ExclamationEqualsToken;
    if (operator !== ts.SyntaxKind.EqualsEqualsEqualsToken
        && operator !== ts.SyntaxKind.ExclamationEqualsEqualsToken && !(tag && loose)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-unknown-text.mjs:110:88"); }
    const input = bound(tag ? unwrapParens(expression.expression) : expression);
    if (!input || input.domain !== 'unknown' || (tag && !nativeTypeTags.has(token.text))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-unknown-text.mjs:112:91"); }
    return {
      condition: tag ? {kind: 'type', name: input.name, tag: token.text}
        : {kind: 'equal', name: input.name, literal: textWireValue(token.text)},
      negate: operator === ts.SyntaxKind.ExclamationEqualsEqualsToken || operator === ts.SyntaxKind.ExclamationEqualsToken,
    };
  };
  const variable = name => ({op: 'var', name});
  const constant = value => ({op: 'const', type: 'text?', value});
  const text = (node, narrowed) => {
    if (node.kind === 'binding') return narrowed.get(node.name) ?? variable(node.name);
    if (node.kind === 'literal') return constant(node.value);
    if (node.kind === 'call') {
      const argumentsInOrder = node.args.map((argument, index) => {
        const value = constant(argument);
        return {
          kind: 'value',
          value: params[index].domain === 'unknown' ? {op: 'as_wide_value', value} : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-unknown-text.mjs:129:86"),
        };
      });
      return {op: 'invoke_arguments', function: node.target, arguments: argumentsInOrder, defaults: []};
    }
    if (node.kind === 'nonempty') {
      const empty = {op: 'value.text_equal', left: text(node.input, narrowed), right: constant('')};
      return {op: 'if', cond: empty, then: text(node.no, narrowed), else: text(node.yes, narrowed)};
    }
    return {op: 'value.text_concat', left: text(node.left, narrowed), right: text(node.right, narrowed)};
  };
  // Only reads already proved to be text by value() reach these projections.
  const projections = new Map(params.filter(param => param.domain === 'unknown').map(param =>
    [param.name, {op: 'wide_text_projection', value: variable(param.name)}]));
  const exceptions = Object.create(null);
  const statements = node => ts.isBlock(node) ? node.statements : [node];
  const statement = (first, depth) => {
    if (ts.isIfStatement(first)) {
      const node = guard(first.expression);
      if (!node) return;
      const taken = sequence(statements(first.thenStatement), depth + 1);
      const other = first.elseStatement ? sequence(statements(first.elseStatement), depth + 1) : [];
      if (!taken || !other) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-unknown-text.mjs:151:29"); }
      const input = variable(node.condition.name);
      const native = node.condition.kind === 'type';
      const test = native
        ? node.condition.tag === 'string' ? {op: 'wide_text_test', value: input}
          : {op: 'native_type_tag_test', name: node.condition.name, tag: textWireValue(node.condition.tag)}
        : node.condition.kind === 'boolean' ? input
          : node.condition.kind === 'equal-text'
            ? {op: 'wide_text_equal', value: input, text: variable(node.condition.text)}
            : {op: 'wide_text_literal_equal', value: input, literal: constant(node.condition.literal)};
      return {op: 'branch', condition: test, yes: node.negate ? other : taken, no: node.negate ? taken : other};
    }
    if (ts.isVariableStatement(first) && first.declarationList.flags & ts.NodeFlags.Const
        && first.declarationList.declarations.length === 1) {
      const [declaration] = first.declarationList.declarations;
      if (ts.isIdentifier(declaration.name) && declaration.initializer) {
        const result = value(declaration.initializer, depth + 1);
        if (result) {
          const name = `<bound:${locals.size}>`;
          locals.set(checker.getSymbolAtLocation(declaration.name), name);
          return {op: 'let', name, value: text(result, projections)};
        }
      }
    }
    if (ts.isReturnStatement(first) && first.expression) {
      const result = value(first.expression, depth + 1);
      if (result) return {op: 'return', value: text(result, projections)};
    }
    if (ts.isThrowStatement(first)) {
      const thrown = nativeTextErrorConstructor(first.expression, checker);
      if (!thrown) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-unknown-text.mjs:180:20"); }
      const message = value(thrown.message, depth + 1);
      if (!message) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-unknown-text.mjs:182:21"); }
      exceptions[thrown.name] = 'text';
      let cause;
      if (thrown.cause) {
        const source = unwrapParens(thrown.cause);
        const observed = bound(source);
        const integer = exactIntegerLiteral(source, sf);
        const decimal = integer === undefined ? exactDecimalToken(source, sf) : undefined;
        if (observed) {
          // Retain the input itself, not its current text projection.
          cause = variable(observed.name);
        } else if (integer !== undefined) {
          cause = {op: 'const', type: 'number', value: integer};
        } else if (decimal) {
          cause = {op: 'const', type: 'decimal', value: decimal};
        } else if (source.kind === ts.SyntaxKind.NullKeyword) {
          cause = constant(null);
        } else if (source.kind === ts.SyntaxKind.TrueKeyword || source.kind === ts.SyntaxKind.FalseKeyword) {
          cause = {op: 'const', type: 'bool', value: source.kind === ts.SyntaxKind.TrueKeyword};
        } else {
          const acquired = value(source, depth + 1);
          if (!acquired) panic.unexpected("[盲点暴力改写] unknown-text assignment has no acquired source");
          cause = text(acquired, projections);
        }
      }
      return {op: 'throw', class: thrown.name, payload: text(message, projections), cause};
    }
  };
  const sequence = (nodes, depth) => {
    guardDepth(depth);
    const steps = [];
    for (const node of nodes) {
      const step = statement(node, depth);
      if (!step) return;
      steps.push(step);
    }
    return steps;
  };
  if (fn.body.statements.some(ts.isIfStatement)) {
    // An earlier closed local binding does not change the later branch's
    // checked narrowing. sequence still proves every preceding statement.
    const steps = sequence(fn.body.statements, 0);
    if (steps) return {params, steps, exceptions, literalCallTargets: [...literalCalls.values()]};
  }
}
