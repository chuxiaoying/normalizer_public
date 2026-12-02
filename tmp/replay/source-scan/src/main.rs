use proc_macro2::Span;
use syn::{parse::Parser, punctuated::Punctuated, spanned::Spanned, visit::{self, Visit}, Block, Expr, Local, Macro, Stmt, Token};
#[derive(Clone)]
struct Site { kind: &'static str, span: Span, name: String, direct: bool }
fn last(path: &syn::Path) -> String { path.segments.last().unwrap().ident.to_string() }
fn macro_site(mac: &Macro) -> Option<Site> {
    let name=last(&mac.path);
    let direct=name=="unreachable" || name=="panic";
    (direct || name.ends_with("_invariant")).then(|| Site{kind:"UNREACHABLE", span:mac.span(), name,direct})
}
fn call_site(call: &syn::ExprCall) -> Option<Site> {
    let Expr::Path(ep)=call.func.as_ref() else { return None };
    let name=last(&ep.path);
    let kind=match name.as_str() {
        "capacity" => "CAPACITY",
        "unexpected" => "UNEXPECTED",
        "raise" => {
            let Some(Expr::Path(arg))=call.args.first() else { return None };
            match last(&arg.path).as_str() {
                "Capacity"=>"CAPACITY", "Unreachable"=>"UNREACHABLE", "NotSupport"=>"NOT_SUPPORT", "Unexpected"=>"UNEXPECTED", _=>return None
            }
        },
        _=>return None
    };
    Some(Site {kind, span:call.span(), name, direct:true})
}
fn expr_site(expr:&Expr) -> Option<Site> {
    match expr {
        Expr::Macro(e)=>macro_site(&e.mac),
        Expr::Call(e)=>call_site(e),
        Expr::MethodCall(e) if e.method=="unwrap_invariant" || e.method=="expect_invariant" =>
            Some(Site {kind:"UNREACHABLE",span:e.method.span(), name:e.method.to_string(),direct:false}),
        _=>None,
    }
}
fn terminal(expr:&Expr)->Option<Site> {
    match expr {
        Expr::Block(e)=>block_terminal(&e.block),
        Expr::Paren(e)=>terminal(&e.expr),
        _=>expr_site(expr).filter(|p|p.direct),
    }
}
fn block_terminal(block:&Block)->Option<Site> {
    match block.stmts.as_slice() {
        [Stmt::Expr(expr,_)]=>terminal(expr),
        [Stmt::Macro(stmt)]=>macro_site(&stmt.mac).filter(|s|s.direct),
        _=>None,
    }
}
fn coords(span:Span)->String {
    let(s,e)=(span.start(),span.end());
    format!("{}\t{}\t{}\t{}",s.line,s.column+1,e.line,e.column+1)
}
struct Scanner<'f>(&'f str);
impl Scanner<'_> {
    fn emit(&self, map:&str, loc:Span, s:&Site) {
        println!("{}\t{}\t{}\t{}\t{}\t{}",self.0,map,coords(loc),coords(s.span),s.kind,s.name);
    }
    fn condition(&self,map:&str,expr:&Expr,s:&Site) {
        match expr {
            Expr::Paren(p)=>self.condition(map,&p.expr,s),
            Expr::Let(e)=>self.emit(map,e.pat.span(),s),
            _=>self.emit(map,expr.span(),s),
        }
    }
}
impl<'ast> Visit<'ast> for Scanner<'_> {
    fn visit_macro(&mut self,node:&'ast Macro) {
        if let Some(s)=macro_site(node) {
            self.emit(if s.direct {"terminal"} else {"conditional"},s.span,&s);
            let names: Vec<_> = node.path.segments.iter().map(|x| x.ident.to_string()).collect();
            if names.first().is_some_and(|x| x=="normalizer_feedback") && names.len()==2 {
                let index=match s.name.as_str() {
                    "assert_invariant"=>1,
                    "assert_eq_invariant"=>2,
                    _=>0,
                };
                if index!=0 {
                    let parser=Punctuated::<Expr,Token![,]>::parse_terminated;
                    if let Ok(args)=parser.parse2(node.tokens.clone()) {
                        if let Some(Expr::Lit(lit))=args.iter().nth(index) {
                            if matches!(lit.lit,syn::Lit::Str(_)) {
                                self.emit("panic-message",lit.span(),&s);
                            }
                        }
                    }
                }
            }
        }
        visit::visit_macro(self,node);
    }
    fn visit_expr(&mut self,node:&'ast Expr) {
        if !matches!(node,Expr::Macro(_)) {
            if let Some(s)=expr_site(node) {self.emit(if s.direct {"terminal"} else {"conditional"},s.span,&s);}
        }
        visit::visit_expr(self,node);
    }
    fn visit_local(&mut self,node:&'ast Local) {
        if let Some((_,expr))=node.init.as_ref().and_then(|i|i.diverge.as_ref()) {
            if let Some(s)=terminal(expr) {self.emit("let-false",node.pat.span(),&s);}
        }
        visit::visit_local(self,node);
    }
    fn visit_expr_if(&mut self,node:&'ast syn::ExprIf) {
        if let Some(s)=block_terminal(&node.then_branch) {self.condition("if-true",&node.cond,&s);}
        if let Some((_,expr))=&node.else_branch {
            if let Some(s)=terminal(expr) {self.condition("if-false",&node.cond,&s);}
        }
        visit::visit_expr_if(self,node);
    }
    fn visit_arm(&mut self,node:&'ast syn::Arm) {
        if let Some(s)=terminal(&node.body) {
            if let Some((_,guard))=&node.guard {self.condition("match-guard",guard,&s);}
            else {self.emit("match-arm",node.pat.span(),&s);}
        }
        visit::visit_arm(self,node);
    }
}
fn main() {
    for path in std::env::args().skip(1) {
        match syn::parse_file(&std::fs::read_to_string(&path).unwrap()) {
            Ok(file)=>Scanner(&path).visit_file(&file),
            Err(err)=>{eprintln!("{path}: {err}");std::process::exit(1);}
        }
    }
}
