use proc_macro2::Span;
use syn::{
    spanned::Spanned,
    visit::{self, Visit},
    Block, Expr, Local, Macro, Stmt,
};
fn explicit(mac: &Macro) -> bool {
    mac.path
        .segments
        .last()
        .is_some_and(|s| s.ident == "unreachable" || s.ident == "panic")
}
fn terminal(expr: &Expr) -> Option<&Macro> {
    match expr {
        Expr::Macro(e) if explicit(&e.mac) => Some(&e.mac),
        Expr::Block(e) => block_terminal(&e.block),
        Expr::Paren(e) => terminal(&e.expr),
        _ => None,
    }
}
fn block_terminal(block: &Block) -> Option<&Macro> {
    match block.stmts.as_slice() {
        [Stmt::Expr(expr, _)] => terminal(expr),
        [Stmt::Macro(stmt)] if explicit(&stmt.mac) => Some(&stmt.mac),
        _ => None,
    }
}
fn coords(span: Span) -> String {
    let (s, e) = (span.start(), span.end());
    format!("{}\t{}\t{}\t{}", s.line, s.column + 1, e.line, e.column + 1)
}
struct Scanner<'f>(&'f str);
impl Scanner<'_> {
    fn guarantee(&self, cond: &Expr, result: bool, mac: &Macro) {
        let typ = if result { "short-true" } else { "short-false" };
        match cond {
            Expr::Paren(p) => self.guarantee(&p.expr, result, mac),
            Expr::Let(e) => self.emit(typ, e.pat.span(), mac),
            Expr::Binary(b) if matches!(b.op, syn::BinOp::And(_)) => {
                if !result {
                    self.guarantee(&b.left, false, mac);
                }
                self.guarantee(&b.right, result, mac);
            }
            Expr::Binary(b) if matches!(b.op, syn::BinOp::Or(_)) => {
                if result {
                    self.guarantee(&b.left, true, mac);
                }
                self.guarantee(&b.right, result, mac);
            }
            _ => self.emit(typ, cond.span(), mac),
        }
    }
    fn emit(&self, typ: &str, loc: Span, mac: &Macro) {
        let msg = mac.tokens.to_string().replace(['\n', '\t'], " ");
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            self.0,
            typ,
            coords(loc),
            coords(mac.span()),
            mac.path.segments.last().unwrap().ident,
            msg
        );
    }
}
impl<'ast> Visit<'ast> for Scanner<'_> {
    fn visit_macro(&mut self, node: &'ast Macro) {
        if explicit(node) {
            self.emit("macro", node.span(), node);
        }
        visit::visit_macro(self, node);
    }
    fn visit_local(&mut self, node: &'ast Local) {
        if let Some(rhs) = &node.init {
            if let Some((_, expr)) = &rhs.diverge {
                if let Some(mac) = terminal(expr) {
                    self.emit("let-false", node.pat.span(), mac);
                }
            }
        }
        visit::visit_local(self, node);
    }
    fn visit_expr_if(&mut self, node: &'ast syn::ExprIf) {
        if let Some(mac) = block_terminal(&node.then_branch) {
            self.emit("if-true", node.cond.span(), mac);
            self.guarantee(&node.cond, true, mac);
        }
        if let Some((_, expr)) = &node.else_branch {
            if let Some(mac) = terminal(expr) {
                self.emit("if-false", node.cond.span(), mac);
                self.guarantee(&node.cond, false, mac);
            }
        }
        visit::visit_expr_if(self, node);
    }
    fn visit_arm(&mut self, node: &'ast syn::Arm) {
        if let Some(mac) = terminal(&node.body) {
            if let Some((_, guard)) = &node.guard {
                self.emit("match-guard", guard.span(), mac);
            } else {
                self.emit("match-arm", node.pat.span(), mac);
            }
        }
        visit::visit_arm(self, node);
    }
}
fn main() {
    for path in std::env::args().skip(1) {
        match syn::parse_file(&std::fs::read_to_string(&path).unwrap()) {
            Ok(file) => Scanner(&path).visit_file(&file),
            Err(err) => {
                eprintln!("{path}: {err}");
                std::process::exit(1);
            }
        }
    }
}
