const fs = require('node:fs');
const ts = require(process.cwd() + '/implementation/tools/frontend/node_modules/typescript');
const types = new Map([
  ['unreachable', 'UNREACHABLE'], ['capacity', 'CAPACITY'],
  ['unsupportedAny', 'NOT_SUPPORT'], ['notSupport', 'NOT_SUPPORT'], ['unexpected', 'UNEXPECTED'],
]);
for (const file of process.argv.slice(2)) {
  const source = ts.createSourceFile(file, fs.readFileSync(file, 'utf8'),
    ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
  const leaf=(n)=>ts.isExpressionStatement(n)||ts.isReturnStatement(n)||ts.isThrowStatement(n);
  function visit(n) {
    if (ts.isCallExpression(n) && ts.isPropertyAccessExpression(n.expression)
       && n.expression.expression.getText(source) === 'panic' && types.has(n.expression.name.text)) {
      const statement = n.parent;
      let exact = n;
      if (leaf(statement) && statement.expression === n) {
        exact = statement;
        if (ts.isBlock(statement.parent) && statement.parent.statements.length === 1) exact = statement.parent;
      }
      console.log([file, exact.getStart(source), exact.end, n.getStart(source), n.end,
        types.get(n.expression.name.text), n.expression.getText(source)].join('\t'));
    }
    ts.forEachChild(n, visit);
  }
  visit(source);
}
