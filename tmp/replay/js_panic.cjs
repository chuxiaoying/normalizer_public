const fs=require('fs');
const ts=require(process.cwd()+'/implementation/tools/frontend/node_modules/typescript');
for(const file of process.argv.slice(2)){
  const ast=ts.createSourceFile(file,fs.readFileSync(file,'utf8'),ts.ScriptTarget.Latest,true,ts.ScriptKind.JS);
  function visit(n){
    if(ts.isThrowStatement(n)&&n.expression&&ts.isNewExpression(n.expression)&&n.expression.expression.getText(ast)==='Error'){
      const message=n.expression.arguments?.[0]?.getText(ast);
      if(message&&/^['"`]invariant:/.test(message)){
        const block=n.parent&&ts.isBlock(n.parent)&&n.parent.statements.length===1 ? n.parent : n;
        console.log([file,block.getStart(ast),block.end,n.getStart(ast),n.end,message].join('\t'));
      }
    }
    ts.forEachChild(n,visit);
  }
  visit(ast);
}
