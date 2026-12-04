import { expectCondition, panic } from '../diagnostics/internal.mjs';
// Closed lowering for a local listener slot and typed synchronous calls.
// A registration writes the lexical callback; dispatch evaluates its body.
import ts from 'typescript';
import { exactDecimalToken, exactIntegerLiteral, textWireValue, unwrapParens } from './source-syntax.mjs';
import { failTypedModule, libraryDeclaration, typedParameterNames } from './typed-module.mjs';
import { closedErrorDeclaration, normalizerMarkers, rejectionNames, retainStateField, singleAnnotatedBinding, stateBinding } from './module-projection.mjs';

const fail = failTypedModule;
const is = (node, kind) => node?.kind === kind;
const named = (node, text) => !!node && ts.isIdentifier(node) && node.text === text;
const value = (type, x) => ({op: 'const', type, value: x});
const nominal = sig => ts.isFunctionTypeNode(sig) && sig.parameters.length === 0
  && is(sig.type, ts.SyntaxKind.StringKeyword);
const portScalarTypes = new Map([
  [ts.SyntaxKind.NumberKeyword, 'decimal'],
  [ts.SyntaxKind.BooleanKeyword, 'bool'],
  [ts.SyntaxKind.StringKeyword, 'text?'],
]);
function callbackType(type) {
  return type && (ts.isParenthesizedTypeNode(type) ? callbackType(type.type) : nominal(type));
}
export function isListenerSlot(declaration) {
  const type = declaration.type;
  return ts.isIdentifier(declaration.name) && !declaration.initializer && type && ts.isUnionTypeNode(type)
    && type.types.length === 2 && type.types.some(callbackType)
    && type.types.some(part => is(part, ts.SyntaxKind.UndefinedKeyword));
}
function blockStatements(node) {
  return ts.isBlock(node) ? [...node.statements] : [node];
}

export function compileTypedListener(checker, sf, fn, modulePath) {
  const params = typedParameterNames(fn);
  const contracts = new Map(), states = new Map(), ports = {}, externalResults = {};
  const boundSignatures = new Map();
  const environment = Object.create(null);
  const exceptions = {TypeError: 'unit'};
  for (const host of sf.statements) {
    if (host === fn || closedErrorDeclaration(host, checker, sf)) continue;
    if (!ts.isVariableStatement(host)) fail('listener requires a closed top-level host declaration');
    const markers = normalizerMarkers(host, fail);
    const root = singleAnnotatedBinding(host, 'listener host must mark one named declaration', fail);
    if (markers.size === 1 && markers.has('entryState') && root.initializer
        && host.declarationList.flags & ts.NodeFlags.Const
        && !host.modifiers?.some(m => is(m, ts.SyntaxKind.DeclareKeyword))) {
      const name = root.name.text;
      states.set(name, {root, ...stateBinding(root, name, modulePath, checker)});
      continue;
    }
    if (!host.modifiers?.some(m => is(m, ts.SyntaxKind.DeclareKeyword))) {
      fail('listener requires a closed top-level host declaration');
    }
    if (markers.size && !markers.has('external') || root.initializer || !root.type || !ts.isTypeLiteralNode(root.type)) {
      fail('listener host requires a closed declared receiver interface or source shape');
    }
    for (const signature of root.type.members) {
      if (!ts.isMethodSignature(signature) || !ts.isIdentifier(signature.name) ||
          signature.questionToken || !is(signature.type, ts.SyntaxKind.VoidKeyword)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:59:86"); }
      const throws = rejectionNames(signature, checker, sf, fail);
      const target = root.name.text + '.' + signature.name.text;
      const parameters = signature.parameters.map(p => {
        const type = portScalarTypes.get(p.type?.kind);
        if (!type || !ts.isIdentifier(p.name) || p.dotDotDotToken || p.questionToken || p.initializer) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:66:104"); }
        return {name: p.name.text, type};
      });
      const key = target + '(' + parameters.map(p => p.type).join(',') + ')';
      const existing = contracts.get(key);
      if (existing) {
        if (existing.throws.length !== throws.length || !throws.every(name => existing.throws.includes(name))) {
          fail('duplicate listener member has inconsistent completion contracts: ' + target);
        }
        boundSignatures.set(signature, existing);
        continue;
      }
      const port = markers.has('external') ? 'sync_' + contracts.size : null;
      const endpoint = modulePath + '#' + target;
      const contract = { declaration: root, port, endpoint, throws };
      contracts.set(key, contract);
      boundSignatures.set(signature, contract);
      if (port) {
        ports[port] = { origin: {path: 'Module.ts', excerpt: host.getText(sf)}, endpoint,
          params: parameters, returns: 'unit', throws, heap_effect: 'none', argument_observation: 'immutable_value', effect: 'sync' };
        externalResults[port] = 'void';
        for (const name of throws) exceptions[name] = 'unit';
      }
    }
  }

  const statements = [...fn.body.statements];
  function registrarOf(statement) {
    if (ts.isFunctionDeclaration(statement)) return {binding: statement, callable: statement};
    if (!ts.isVariableStatement(statement) || !(statement.declarationList.flags & ts.NodeFlags.Const)
        || statement.declarationList.declarations.length !== 1) return;
    const [binding] = statement.declarationList.declarations;
    const callable = binding.initializer && unwrapParens(binding.initializer);
    if (ts.isIdentifier(binding.name) && callable && ts.isArrowFunction(callable) && ts.isBlock(callable.body)) {
      return {binding, callable};
    }
  }
  const registrarIndex = statements.findIndex(st => Boolean(registrarOf(st)));
  if (registrarIndex < 1) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:106:27"); }
  const prefix = statements.slice(0, registrarIndex);
  const slots = prefix.flatMap(st => ts.isVariableStatement(st)
    && st.declarationList.flags & ts.NodeFlags.Let ? [...st.declarationList.declarations] : []);
  const [declaration, call, ...dispatches] = statements.slice(registrarIndex);
  const {binding, callable: registrar} = registrarOf(declaration);
  const declarationOf = node => checker.getSymbolAtLocation(node)?.valueDeclaration;
  const observedSlots = new Set();
  for (const st of dispatches) {
    const scan = node => {
      if (ts.isCallExpression(node)) {
        let target = unwrapParens(node.expression);
        if (ts.isNonNullExpression(target)) target = unwrapParens(target.expression);
        if (ts.isIdentifier(target)) {
          const dec = declarationOf(target);
          if (slots.includes(dec)) observedSlots.add(dec);
        }
      }
      ts.forEachChild(node, scan);
    };
    scan(st);
  }
  const pending = [...observedSlots][0];
  const parameter = registrar.parameters[0];
  const registration = call && statementCall(call);
  const arrow = registration?.arguments[0];
  const body = arrow && ts.isArrowFunction(arrow) && ts.isBlock(arrow.body) && arrow.body.statements;
  const returns = body?.at?.(-1);
  if (fn.asteriskToken || fn.modifiers?.some((m) => is(m, ts.SyntaxKind.AsyncKeyword))
      || observedSlots.size > 1
      || !prefix.every(st => ts.isVariableStatement(st) && st.declarationList.declarations.every(dec =>
        ts.isIdentifier(dec.name) && (st.declarationList.flags & ts.NodeFlags.Const ? dec.initializer
          : slots.includes(dec) && isListenerSlot(dec))))
      || !binding.name || !registrar.body || registrar.asteriskToken
      || registrar.modifiers || registrar.parameters.length !== 1
      || !ts.isIdentifier(parameter.name) || !callbackType(parameter.type) || parameter.initializer
      || parameter.dotDotDotToken || parameter.questionToken
      || !registration || registration.questionDotToken || registration.arguments.length !== 1
      || !named(registration.expression, binding.name.text) || declarationOf(registration.expression) !== binding || !body || arrow.modifiers
      || arrow.parameters.some(p => (!p.questionToken && !p.initializer) || p.dotDotDotToken || !ts.isIdentifier(p.name))
      || !returns || !ts.isReturnStatement(returns) || !returns.expression
      || !(checker.getTypeAtLocation(returns.expression).flags & ts.TypeFlags.StringLike
          || checker.getTypeAtLocation(returns.expression).types?.every(alt => alt.flags & ts.TypeFlags.StringLike))) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:148:119"); }
  const callback = body.slice(0, -1);
  let serial = 0;
  const steps = [];
  function statementExpression(st) {
    if (ts.isExpressionStatement(st)) return st.expression;
  }
  function statementCall(st) {
    const expr = statementExpression(st);
    if (expr && ts.isCallExpression(expr)) return expr;
  }
  function callExpression(st) {
    const expr = statementCall(st);
    if (expr && !expr.questionDotToken && !expr.arguments.length) return expr.expression;
  }
  const entryBindings = new Map(fn.parameters.map((p, position) => [p, {position, name: p.name.text, type: 'bool'}]));
  const callbackDefaults = new Map();
  const registrarCaptures = new Set();
  const callbackCells = new Set();
  function argument(arg, inRegistrar) {
    const node = unwrapParens(arg);
    if (is(node, ts.SyntaxKind.TrueKeyword) || is(node, ts.SyntaxKind.FalseKeyword)) {
      return value('bool', is(node, ts.SyntaxKind.TrueKeyword));
    }
    if (ts.isIdentifier(node)) {
      const declared = declarationOf(node);
      if (declared === parameter) return callbackArg;
      if (callbackDefaults.has(declared)) return callbackDefaults.get(declared);
      const binding = entryBindings.get(declared);
      if (binding) {
        if (!inRegistrar) return variable(binding.name);
        registrarCaptures.add(binding);
        return variable('listener_capture_' + binding.position);
      }
    }
    const integer = exactIntegerLiteral(node, sf);
    if (integer !== undefined) return {op: 'widen_integer', value: value('number', integer)};
    const decimal = exactDecimalToken(node, sf);
    if (decimal) return value('decimal', decimal);
    if (ts.isStringLiteralLike(node)) return value('text?', textWireValue(node.text));
    if (ts.isConditionalExpression(node)) {
      return {op: 'if', cond: gate(node.condition, inRegistrar),
        then: argument(node.whenTrue, inRegistrar), else: argument(node.whenFalse, inRegistrar)};
    }
    if (ts.isCallExpression(node) && !node.questionDotToken && !node.arguments.length) {
      const target = unwrapParens(node.expression);
      const name = ts.isNonNullExpression(target) ? unwrapParens(target.expression) : target;
      const declared = ts.isIdentifier(name) && declarationOf(name);
      if (declared === parameter) return {op: 'invoke_closure', callee: callbackArg, missing: 'TypeError', returns: 'text?'};
      if (cells.has(declared)) {
        if (ts.findAncestor(node, ancestor => ancestor === arrow)) callbackCells.add(cells.get(declared));
        return {op: 'invoke_closure', callee: readCell(declared), missing: 'TypeError', returns: 'text?'};
      }
    }
    return libraryTextCall(node, inRegistrar) ?? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:204:50");
  }
  function libraryTextCall(call, inRegistrar) {
    if (!call || !ts.isCallExpression(call) || call.questionDotToken) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:207:71"); }
    const callee = unwrapParens(call.expression);
    if (!ts.isIdentifier(callee) && (!ts.isPropertyAccessExpression(callee) || callee.questionDotToken)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:209:106"); }
    const signature = checker.getResolvedSignature(call);
    if (!libraryDeclaration(signature?.getDeclaration())
        || !(checker.getReturnTypeOfSignature(signature).flags & ts.TypeFlags.StringLike)) return;
    const args = ts.isPropertyAccessExpression(callee) ? [callee.expression, ...call.arguments] : call.arguments;
    const operands = args.map(arg => argument(arg, inRegistrar));
    const at = sf.getLineAndCharacterOfPosition(call.getStart(sf));
    return {op: 'source.unavailable_call', returns: 'text?', target: callee.getText(sf),
      location: modulePath + ':' + (at.line + 1) + ':' + (at.character + 1), operands};
  }
  function lowerExternal(st, sink, inRegistrar) {
    const unavailable = libraryTextCall(statementCall(st), inRegistrar);
    if (unavailable) {
      sink.push({op: 'discard', value: unavailable});
      return;
    }
    const call = statementCall(st);
    const callee = call && unwrapParens(call.expression);
    if (!callee || !ts.isPropertyAccessExpression(callee) || !ts.isIdentifier(callee.expression)
        || call.questionDotToken || callee.questionDotToken || call.arguments.some(ts.isSpreadElement)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:228:105"); }
    const target = callee.expression.text + '.' + callee.name.text;
    const signature = checker.getResolvedSignature(call)?.getDeclaration();
    const contract = boundSignatures.get(signature);
    const port = contract && declarationOf(callee.expression) === contract.declaration ? contract.port : panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:234:106");
    const args = call.arguments.map(arg => argument(arg, inRegistrar));
    sink.push({op: 'call_sync', port, target: port ? contract.endpoint : target,
      site: 'sync_call_' + serial++, args});
  }
  function lowerObserved(st, sink, inRegistrar = false) {
    const expr = statementExpression(st);
    if (!expr || !ts.isBinaryExpression(expr) || !is(expr.operatorToken, ts.SyntaxKind.EqualsToken)
        || !ts.isPropertyAccessExpression(expr.left)) return lowerExternal(st, sink, inRegistrar);
    let root = expr.left;
    const path = [];
    while (ts.isPropertyAccessExpression(root) && !root.questionDotToken) {
      path.unshift(root.name.text);
      root = unwrapParens(root.expression);
    }
    const state = ts.isIdentifier(root) && states.get(root.text);
    if (!state || declarationOf(root) !== state.root) fail('listener state write has no bound @N entryState root');
    let field = state.fields;
    for (const segment of path) {
      if (!field || typeof field !== 'object' || !Object.hasOwn(field, segment)) {
        fail('listener state write requires a declared state field: ' + [root.text, ...path].join('.'));
      }
      field = field[segment];
    }
    const rhs = unwrapParens(expr.right);
    let written;
    const number = field === 'number' ? exactIntegerLiteral(rhs, sf) : undefined;
    if (number !== undefined) {
      written = value('number', number);
    } else if (field === 'bool' && (is(rhs, ts.SyntaxKind.TrueKeyword) || is(rhs, ts.SyntaxKind.FalseKeyword))) {
      written = value('bool', is(rhs, ts.SyntaxKind.TrueKeyword));
    } else {
      expectCondition(field === 'bool' && ts.isIdentifier(rhs) && fn.parameters.includes(declarationOf(rhs)), 'unexpected listener assignment');
      written = {op: 'var', name: rhs.text};
    }
    retainStateField(environment, root.text, path, state.source, field);
    sink.push({op: 'write_state', target: [root.text, ...path], value: written});
  }
  const invokeClosure = callee => ({op: 'invoke_closure_discard', callee, missing: 'TypeError', returns: 'text?'});
  const variable = name => ({op: 'var', name});
  const usedNames = new Set([...params, ...prefix.flatMap(st => st.declarationList.declarations.map(d => d.name.text))]);
  function localName(candidate) {
    while (usedNames.has(candidate)) candidate += '_';
    usedNames.add(candidate);
    return candidate;
  }
  const cells = new Map(slots.map((slot, i) => [slot, localName('listener_cell_' + i)]));
  const readCell = slot => ({op: 'read_cell', cell: variable(cells.get(slot))});
  const callbackTarget = 'listener_callback';
  const registrarTarget = 'listener_registration';
  const callbackArg = variable('candidate_callback');
  const unitReturn = () => ({op: 'return', value: value('unit', null)});
  for (const st of prefix) {
    for (const dec of st.declarationList.declarations) {
      if (cells.has(dec)) {
        steps.push({op: 'let', name: cells.get(dec), value: {op: 'new_cell'}});
      } else {
        const init = argument(dec.initializer, false);
        const parts = checker.getTypeAtLocation(dec.name);
        const types = parts.isUnion() ? panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:293:41") : [parts];
        const scalar = [[ts.TypeFlags.BooleanLike, 'bool'], [ts.TypeFlags.StringLike, 'text?'], [ts.TypeFlags.NumberLike, 'decimal']]
          .find(([flags]) => types.every(part => part.flags & flags));
        if (!scalar) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:296:22"); }
        const name = dec.name.text;
        steps.push({op: 'let', name, value: init});
        entryBindings.set(dec, {position: entryBindings.size, name, type: scalar[1]});
      }
    }
  }
  const callbackSteps = [];
  for (const param of arrow.parameters) {
    if (!param.initializer) continue;
    // Calls of this zero-argument callback evaluate its defaults in declaration order.
    const name = localName('listener_default_' + callbackDefaults.size);
    callbackSteps.push({op: 'let', name, value: argument(param.initializer, false)});
    callbackDefaults.set(param, variable(name));
  }
  for (const st of callback) lowerObserved(st, callbackSteps);
  callbackSteps.push({op: 'return', value: argument(returns.expression, false)});
  const registrarSteps = [];
  function lowerRegistrar(st, sink) {
    const expr = statementExpression(st);
    if (expr && ts.isBinaryExpression(expr) && is(expr.operatorToken, ts.SyntaxKind.EqualsToken)
        && ts.isIdentifier(expr.left) && ts.isIdentifier(expr.right)
        && declarationOf(expr.right) === parameter) {
      const left = declarationOf(expr.left);
      if (slots.includes(left)) {
        sink.push({op: 'store_cell', cell: variable(cells.get(left)), value: callbackArg});
      } else if (left !== parameter) panic.unexpected("coverage blind spot: frontend/module-listener.mjs:224:38");
    } else if (callExpression(st) && declarationOf(callExpression(st)) === parameter) {
      sink.push(invokeClosure(callbackArg));
    } else {
      lowerObserved(st, sink, true);
    }
  }
  lowerStatements(registrar.body.statements, registrarSteps, lowerRegistrar, true);
  registrarSteps.push(unitReturn());
  const captures = [...Array.from(entryBindings.values(), ({name, type}) => ({name, type})),
    ...Array.from(callbackCells, name => ({name, type: 'ref?'}))];
  const helpers = new Map([
    [callbackTarget, {params: captures, returns: 'text?',
      origin: {path: 'Module.ts', excerpt: arrow.getText(sf)},
      body: {op: 'action', returns: 'text?', steps: callbackSteps}}],
    [registrarTarget, {params: [{name: callbackArg.name, type: 'ref?'}, ...Array.from(cells.values(), name => ({name, type: 'ref?'})),
      ...Array.from(registrarCaptures, ({position, type}) => ({name: 'listener_capture_' + position, type}))],
      returns: 'unit', origin: {path: 'Module.ts', excerpt: registrar.getText(sf)},
      body: {op: 'action', returns: 'unit', steps: registrarSteps}}],
  ]);
  steps.push({op: 'invoke_discard', call: {op: 'invoke', function: registrarTarget, args: [
    {op: 'allocate_closure', function: callbackTarget, captures: captures.map(({name}) => variable(name))},
    ...Array.from(cells.values(), variable), ...Array.from(registrarCaptures, ({name}) => variable(name)),
  ]}});
  function numericTruthOperand(node) {
    node = unwrapParens(node);
    while (ts.isPrefixUnaryExpression(node)
        && (node.operator === ts.SyntaxKind.PlusToken || node.operator === ts.SyntaxKind.MinusToken)) {
      node = unwrapParens(node.operand);
    }
    if (!ts.isNumericLiteral(node)) { panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:352:37"); }
    const spelling = node.getText().replaceAll('_', '');
    const radix = ({x: 16, o: 8, b: 2})[spelling.slice(0, 2).toLowerCase()[1]];
    const prefixed = /^0[xob]/i.test(spelling);
    const digits = prefixed ? spelling.slice(2) : spelling.split(/[eE]/, 1)[0].replace('.', '');
    return {op: 'value.exact_numeric_truth', radix: prefixed ? radix : 10, digits};
  }
  function gate(node, inRegistrar = false) {
    node = unwrapParens(node);
    if (ts.isIdentifier(node) && (entryBindings.has(declarationOf(node)) || panic.unexpected("coverage blind spot: 76f87b862:tools/frontend/module-listener.mjs:361:77"))
        && checker.getTypeAtLocation(node).flags & ts.TypeFlags.BooleanLike) return argument(node, inRegistrar);
    if (ts.isBinaryExpression(node)
        && [ts.SyntaxKind.EqualsEqualsEqualsToken, ts.SyntaxKind.ExclamationEqualsEqualsToken].includes(node.operatorToken.kind)) {
      const left = unwrapParens(node.left), right = unwrapParens(node.right);
      const both = flag => [left, right].every(operand => {
        const type = checker.getTypeAtLocation(operand);
        return (type.isUnion() ? type.types : [type]).every(part => part.flags & flag);
      });
      let test;
      if (both(ts.TypeFlags.BooleanLike)) {
        test = {op: 'eq', left: gate(left, inRegistrar), right: gate(right, inRegistrar)};
      } else if (both(ts.TypeFlags.StringLike)) {
        test = {op: 'value.text_equal', left: argument(left, inRegistrar), right: argument(right, inRegistrar)};
      } else if (inRegistrar && ts.isIdentifier(left) && ts.isIdentifier(right)) {
        const closure = operand => {
          const binding = declarationOf(operand);
          if (binding === parameter) return callbackArg;
          if (cells.has(binding)) return readCell(binding);
        };
        const a = closure(left), b = closure(right);
        if (a && b) test = {op: 'same_closure', left: a, right: b};
      }
      if (test) return is(node.operatorToken, ts.SyntaxKind.ExclamationEqualsEqualsToken) ? {op: 'not', value: test} : test;
    }
    if (is(node, ts.SyntaxKind.TrueKeyword) || is(node, ts.SyntaxKind.FalseKeyword)) return value('bool', is(node, ts.SyntaxKind.TrueKeyword));
    if (ts.isPrefixUnaryExpression(node) && node.operator === ts.SyntaxKind.ExclamationToken) {
      const operand = gate(node.operand, inRegistrar);
      return {op: 'not', value: operand};
    }
    return numericTruthOperand(node);
  }
  function dispatch(st, sink) {
    const raw = callExpression(st);
    let expr = raw && unwrapParens(raw);
    if (expr && ts.isNonNullExpression(expr)) expr = unwrapParens(expr.expression);
    if (pending && named(expr, pending.name.text) && declarationOf(expr) === pending) {
      sink.push(invokeClosure(readCell(pending)));
    } else {
      lowerObserved(st, sink);
    }
  }
  function lowerStatements(statements, sink, lower, inRegistrar) {
    for (const st of statements) {
      if (ts.isIfStatement(st)) {
        const condition = gate(st.expression, inRegistrar);
        const yes = [], no = [];
        lowerStatements(blockStatements(st.thenStatement), yes, lower, inRegistrar);
        if (st.elseStatement) lowerStatements(blockStatements(st.elseStatement), no, lower, inRegistrar);
        sink.push({op: 'branch', condition, yes, no});
      } else {
        lower(st, sink);
      }
    }
  }
  lowerStatements(dispatches, steps, dispatch, false);
  steps.push(unitReturn());
  return {params, excerpt: fn.getText(sf), ports, externalResults, helperBodies: helpers,
    ...(Object.keys(environment).length && {environment, filterStateToObserved: true}),
    exceptions,
    result: {op: 'action', returns: 'unit', steps}};
}
