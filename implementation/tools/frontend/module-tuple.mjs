// Shared module front end for a typed, nonescaping tuple and its observations.
// The emitted plan keeps source branches and literal slots; the kernel executes it.
import ts from 'typescript';
import { expectCondition, panic } from '../diagnostics/internal.mjs';
import { exactDecimalToken, exactIntegerLiteral, unwrapParens as unwrap } from './source-syntax.mjs';
import {failTypedModule, typedParameterNames, typedIdentifier} from './typed-module.mjs';

const n = (op, fields) => ({op, ...fields});
const variable = name => n('var', {name});
const literal = (type, value) => n('const', {type, value});
const choose = (cond, then, otherwise) => n('if', {cond, then, else: otherwise});
const has = (node, kind) => node?.modifiers?.some(m => m.kind === kind);
const fail = failTypedModule;
const uid = typedIdentifier;

export function compileTypedTuple(checker, sf, fn) {
  const [bind, ret, ...other] = fn.body.statements;
  const declarations = bind && ts.isVariableStatement(bind)
    && (bind.declarationList.flags & ts.NodeFlags.Const) && bind.declarationList.declarations;
  const decl = declarations?.[0];
  const call = decl?.initializer && unwrap(decl.initializer);
  const helper = call && ts.isCallExpression(call) && checker.getResolvedSignature(call)?.declaration;
  const typeName = helper?.type;
  const closedSync = (dec) => dec?.name && uid(dec.name.text) && dec.body
    && !dec.asteriskToken && !has(dec, ts.SyntaxKind.AsyncKeyword);
  const direct = call && ts.isArrayLiteralExpression(call);
  if (!closedSync(fn) || !direct && (!helper || helper.parent !== sf || helper === fn
      || !ts.isFunctionDeclaration(helper) || !closedSync(helper))
      || fn.type?.kind !== ts.SyntaxKind.NumberKeyword || has(helper, ts.SyntaxKind.ExportKeyword)
      || other.length || declarations?.length !== 1
      || !ret || !ts.isReturnStatement(ret) || !ret.expression || !ts.isArrayBindingPattern(decl.name)
      || !direct && (!call || !ts.isCallExpression(call) || call.questionDotToken
      || !ts.isIdentifier(call.expression) || call.expression.text !== helper.name.text
      || call.arguments.length !== helper.parameters.length || !typeName
      || !ts.isTypeReferenceNode(typeName) || !ts.isIdentifier(typeName.typeName)
      || !sf.statements.some((item) => ts.isTypeAliasDeclaration(item)
        && item.name.text === typeName.typeName.text && ts.isTupleTypeNode(item.type)))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:37:90"); }
  const params = typedParameterNames(fn);
  const inputScope = new Map(params.map(name => [name, variable(name)]));
  expectCondition(!direct, 'unexpected direct tuple helper');
  const helperParams = typedParameterNames(helper);
  const builtinBoolean = expr => ts.isCallExpression(expr) && !expr.questionDotToken
    && ts.isIdentifier(expr.expression) && expr.expression.text === 'Boolean'
    && expr.arguments.length === 1
    && checker.getSymbolAtLocation(expr.expression)?.declarations?.every(dec => dec.getSourceFile().isDeclarationFile);
  const builtinUndefined = expr => ts.isIdentifier(expr) && expr.text === 'undefined'
    && !checker.getSymbolAtLocation(expr)?.declarations?.some(dec => !dec.getSourceFile().isDeclarationFile);

  function lowerBool(expr, scope) {
    expr = unwrap(expr);
    if (ts.isIdentifier(expr) && scope.has(expr.text)) return scope.get(expr.text);
    if (expr.kind === ts.SyntaxKind.TrueKeyword || expr.kind === ts.SyntaxKind.FalseKeyword) {
      return literal('bool', expr.kind === ts.SyntaxKind.TrueKeyword);
    }
    if (builtinBoolean(expr)) return lowerBool(expr.arguments[0], scope);
    if (ts.isBinaryExpression(expr) && expr.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken) {
      return choose(simpleBool(expr.left, scope), simpleBool(expr.right, scope), literal('bool', false));
    }
    if (ts.isPrefixUnaryExpression(expr) && expr.operator === ts.SyntaxKind.ExclamationToken) {
      const operand = lowerBool(expr.operand, scope);
      if (operand) return n('not', {value: operand});
    }
  }
  function simpleBool(expr, scope) {
    return lowerBool(expr, scope) ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:67:38");
  }
  // Acquire arguments in source order in the engine, even when a helper
  // formal is unused. The tuple plan refers only to those acquired slots.
  const argumentsSetup = helperParams.map((name, i) => ({
    op: 'let', name: `<bound:${i}>`, value: simpleBool(call.arguments[i], inputScope),
  }));
  const scope = new Map(helperParams.map((name, i) => [name, variable(argumentsSetup[i].name)]));
  function tupleNumber(expr) {
    const integer = exactIntegerLiteral(expr, sf);
    if (integer !== undefined) return {type: 'number', value: integer};
    const decimal = exactDecimalToken(expr, sf);
    if (decimal) return {type: 'decimal', value: decimal};
  }
  function slot(expr, locals) {
    expr = unwrap(expr);
    if (builtinUndefined(expr)) return {kind: 'undefined'};
    if (expr.kind === ts.SyntaxKind.NullKeyword) return {kind: 'null'};
    if (ts.isIdentifier(expr) && locals.has(expr.text)) {
      return {kind: 'bound_boolean', name: locals.get(expr.text).name};
    }
    if (ts.isStringLiteral(expr)) return {kind: 'text', value: expr.text};
    const number = tupleNumber(expr);
    if (number) return {kind: 'number', value: number};
    const invalidSlot = 'tuple requires literal slots or distinct literal scalar record fields';
    if (!ts.isObjectLiteralExpression(expr)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:91:46"); }
    const fields = Object.create(null);
    for (const prop of expr.properties) {
      if (!ts.isPropertyAssignment(prop)
          || !(ts.isIdentifier(prop.name) || ts.isStringLiteral(prop.name)) || !uid(prop.name.text)
          || prop.name.text === '__proto__' || Object.hasOwn(fields, prop.name.text)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:96:87"); }
      const value = unwrap(prop.initializer);
      if (ts.isStringLiteral(value)) fields[prop.name.text] = value.text;
      else if ([ts.SyntaxKind.TrueKeyword, ts.SyntaxKind.FalseKeyword].includes(value.kind)) {
        fields[prop.name.text] = value.kind === ts.SyntaxKind.TrueKeyword;
      } else fields[prop.name.text] = tupleNumber(value) ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:101:61");
    }
    return {kind: 'record', fields};
  }
  function tupleReturn(st, locals) {
    const expression = ts.isReturnStatement(st) && st.expression && unwrap(st.expression);
    if (expression && ts.isArrayLiteralExpression(expression)) {
      return {kind: 'literal', items: expression.elements.map(item => slot(item, locals))};
    }
  }
  let nextBinding = helperParams.length;
  function plan(statements, locals, after) {
    const [head, ...tail] = statements;
    // Falling off a selected block completes that block normally. Only
    // an exhausted outer function has no continuation.
    if (!head) return after ? after() : {kind: 'no_result'};
    const next = () => plan(tail, locals, after);
    if (ts.isBlock(head)) return plan([...head.statements], locals, next);
    if (ts.isVariableStatement(head) && (head.declarationList.flags & ts.NodeFlags.Const)
        && head.declarationList.declarations.every(decl => ts.isIdentifier(decl.name))) {
      const inner = new Map(locals);
      const bindings = [];
      for (const decl of head.declarationList.declarations) {
        const value = simpleBool(decl.initializer, inner);
        const name = `<bound:${nextBinding++}>`;
        inner.set(decl.name.text, variable(name));
        bindings.push({name, value});
      }
      return bindings.reduceRight((body, binding) => ({kind: 'bind', ...binding, body}), plan(tail, inner, after));
    }
    if (ts.isIfStatement(head)) {
      const cond = simpleBool(head.expression, locals);
      const arm = statement => !statement ? next()
        : plan(ts.isBlock(statement) ? [...statement.statements] : [statement], locals, next);
      return {kind: 'branch', cond, yes: arm(head.thenStatement), no: arm(head.elseStatement)};
    }
    return tupleReturn(head, locals) ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:137:41");
  }

  const positions = new Map();
  const defaults = [];
  for (const [index, element] of decl.name.elements.entries()) {
    if (!ts.isIdentifier(element.name) || !uid(element.name.text)
        || positions.has(element.name.text) || inputScope.has(element.name.text)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:144:83"); }
    if (element.initializer) defaults[index] = slot(element.initializer, inputScope);
    positions.set(element.name.text, {index, rest: Boolean(element.dotDotDotToken)});
  }
  const observed = new Map();
  const reserved = new Set(params);
  let nextProbe = 0;
  function observe(kind, fields) {
    const key = JSON.stringify([kind, fields]);
    if (!observed.has(key)) {
      let name;
      do { name = 'tuple_probe_' + nextProbe++; } while (reserved.has(name));
      reserved.add(name);
      observed.set(key, {kind, name, ...fields});
    }
    return variable(observed.get(key).name);
  }
  const position = expr => {
    const value = unwrap(expr);
    if (ts.isIdentifier(value)) return positions.get(value.text);
  };
  function restLength(expr) {
    if (ts.isPropertyAccessExpression(expr) && expr.name.text === 'length') {
      const item = position(expr.expression);
      if (item?.rest) return observe('rest_length', {from: item.index});
    }
  }
  function optionalTextLength(expr) {
    expr = unwrap(expr);
    if (!ts.isPropertyAccessExpression(expr) || !expr.questionDotToken || expr.name.text !== 'length') return;
    const item = position(expr.expression);
    if (!item || item.rest) return;
    const receiver = checker.getNonNullableType(checker.getTypeAtLocation(expr.expression));
    if (!(receiver.types ?? [receiver]).every(part => part.flags & ts.TypeFlags.StringLike)) return;
    return observe('optional_text_utf16_length', {index: item.index});
  }
  const isUndefined = value => n('value.is_undefined', {value});
  function truth(expr) {
    expr = unwrap(expr);
    if (builtinBoolean(expr)) return truth(expr.arguments[0]);
    const directSlot = position(expr);
    if (directSlot && !directSlot.rest) return observe('slot_truth', {index: directSlot.index});
    const textLength = optionalTextLength(expr);
    if (textLength) return choose(isUndefined(textLength), literal('bool', false),
      n('exact_decimal_binary', {operator: 'Gt', left: textLength, right: literal('number', '0')}));
    const length = restLength(expr);
    if (length) return n('exact_decimal_binary', {operator: 'Gt', left: length, right: literal('number', '0')});
    if (ts.isBinaryExpression(expr)) {
      if (expr.operatorToken.kind === ts.SyntaxKind.GreaterThanToken) {
        return n('exact_decimal_binary', {operator: 'Gt', left: numeric(expr.left), right: numeric(expr.right)});
      }
      if (expr.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken) {
        return choose(truth(expr.left), truth(expr.right), literal('bool', false));
      }
      if ([ts.SyntaxKind.EqualsEqualsEqualsToken, ts.SyntaxKind.ExclamationEqualsEqualsToken].includes(expr.operatorToken.kind)) {
        const sides = [unwrap(expr.left), unwrap(expr.right)];
        const undefinedPosition = sides.findIndex(builtinUndefined);
        let tested;
        if (undefinedPosition < 0) {
          const booleanPosition = sides.findIndex(side =>
            side.kind === ts.SyntaxKind.TrueKeyword || side.kind === ts.SyntaxKind.FalseKeyword);
          const item = booleanPosition < 0 ? undefined : position(sides[1 - booleanPosition]);
          if (item && !item.rest) {
            tested = observe('slot_is_boolean', {
              index: item.index, value: sides[booleanPosition].kind === ts.SyntaxKind.TrueKeyword,
            });
          } else {
            tested = n('eq', {left: simpleBool(expr.left, inputScope), right: simpleBool(expr.right, inputScope)});
          }
        } else {
          const item = position(sides[1 - undefinedPosition]);
          if (!item || item.rest) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:193:35"); }
          tested = observe('is_undefined', {index: item.index});
        }
        return expr.operatorToken.kind === ts.SyntaxKind.ExclamationEqualsEqualsToken
          ? n('not', {value: tested}) : tested;
      }
    }
    if (ts.isPropertyAccessExpression(expr)) {
      const item = position(expr.expression);
      const type = checker.getTypeAtLocation(expr);
      if (!item || item.rest) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:203:31"); }
      const receiver = checker.getNonNullableType(checker.getTypeAtLocation(expr.expression));
      if (!expr.questionDotToken && expr.name.text === 'length'
          && (receiver.types ?? [receiver]).every(part => part.flags & ts.TypeFlags.StringLike)) {
        return observe('slot_truth', {index: item.index});
      }
      const alternatives = type.types ?? [type];
      const scalar = ts.TypeFlags.BooleanLike | ts.TypeFlags.NumberLike;
      if (!alternatives.some(alt => alt.flags & scalar)
          || !alternatives.every(alt => alt.flags & (scalar | ts.TypeFlags.Undefined))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:212:89"); }
      return observe('optional_flag', {index: item.index, field: expr.name.text});
    }
    panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:217:5");
  }
  function numeric(expr) {
    expr = unwrap(expr);
    if (ts.isConditionalExpression(expr)) return choose(truth(expr.condition), numeric(expr.whenTrue), numeric(expr.whenFalse));
    if (ts.isBinaryExpression(expr) && expr.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken) {
      const length = optionalTextLength(expr.left);
      if (length) return choose(isUndefined(length), numeric(expr.right), length);
    }

    if (ts.isBinaryExpression(expr) && expr.operatorToken.kind === ts.SyntaxKind.PlusToken) {
      // Both operands must independently lower to integer-valued tuple
      // observations or literals. Do not coerce text, missing slots or flags.
      return n('add', {left: numeric(expr.left), right: numeric(expr.right)});
    }
    const number = exactIntegerLiteral(expr, sf);
    if (number !== undefined) return literal('number', number);
    return restLength(expr) ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-tuple.mjs:224:32");
  }
  const body = numeric(ret.expression);
  const tuple = plan([...helper.body.statements], scope);
  if (!tuple) panic.unexpected('a checked tuple plan must return a plan object');
  const observation = n('value.observe_tuple', {tuple, observations: [...observed.values()], body});
  if (defaults.length) observation.defaults = defaults;
  return {params, excerpt: fn.getText(sf), result: argumentsSetup.length ? n('action', {
    returns: 'number', steps: [...argumentsSetup, {op: 'return', value: observation}],
  }) : observation};
}
