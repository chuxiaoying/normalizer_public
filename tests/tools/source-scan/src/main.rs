use proc_macro2::Span;
use syn::{
    parse::Parser,
    punctuated::Punctuated,
    spanned::Spanned,
    visit::{self, Visit},
    Block, Expr, Local, Macro, Stmt, Token,
};
#[derive(Clone)]
struct Site {
    kind: &'static str,
    span: Span,
    name: String,
    direct: bool,
}
fn last(path: &syn::Path) -> String {
    path.segments.last().unwrap().ident.to_string()
}
fn macro_site(mac: &Macro) -> Option<Site> {
    let name = last(&mac.path);
    let direct = name == "unreachable" || name == "panic";
    (direct || name.ends_with("_invariant")).then(|| Site {
        kind: "UNREACHABLE",
        span: mac.span(),
        name,
        direct,
    })
}
fn call_site(call: &syn::ExprCall) -> Option<Site> {
    let Expr::Path(ep) = call.func.as_ref() else {
        return None;
    };
    let name = last(&ep.path);
    let kind = match name.as_str() {
        "capacity" => "CAPACITY",
        "unexpected" => "UNEXPECTED",
        "raise" => {
            let Some(Expr::Path(arg)) = call.args.first() else {
                return None;
            };
            match last(&arg.path).as_str() {
                "Capacity" => "CAPACITY",
                "Unreachable" => "UNREACHABLE",
                "NotSupport" => "NOT_SUPPORT",
                "Unexpected" => "UNEXPECTED",
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(Site {
        kind,
        span: call.span(),
        name,
        direct: true,
    })
}
fn expr_site(expr: &Expr) -> Option<Site> {
    match expr {
        Expr::Macro(e) => macro_site(&e.mac),
        Expr::Call(e) => call_site(e),
        Expr::MethodCall(e) if e.method == "unwrap_invariant" || e.method == "expect_invariant" => {
            Some(Site {
                kind: "UNREACHABLE",
                span: e.method.span(),
                name: e.method.to_string(),
                direct: false,
            })
        }
        _ => None,
    }
}
fn terminal(expr: &Expr) -> Option<Site> {
    match expr {
        Expr::Block(e) => block_terminal(&e.block),
        Expr::Paren(e) => terminal(&e.expr),
        _ => expr_site(expr).filter(|p| p.direct),
    }
}
fn block_terminal(block: &Block) -> Option<Site> {
    match block.stmts.as_slice() {
        [Stmt::Expr(expr, _)] => terminal(expr),
        [Stmt::Macro(stmt)] => macro_site(&stmt.mac).filter(|s| s.direct),
        _ => None,
    }
}
// A guarded constant block retains evaluation of the actual condition and
// returns the checked value. The contradictory compiler edge cannot continue.
fn local_reference(expr: &Expr, name: &syn::Ident) -> bool {
    match expr {
        Expr::Path(path) => path.path.is_ident(name),
        Expr::Paren(paren) => local_reference(&paren.expr, name),
        _ => false,
    }
}

fn checked_local(stmts: &[Stmt]) -> Option<(bool, Site)> {
    let [Stmt::Local(local), Stmt::Expr(Expr::If(test), _), Stmt::Expr(result, None)] = stmts
    else {
        return None;
    };
    let syn::Pat::Ident(binding) = &local.pat else {
        return None;
    };
    let initializer = local.init.as_ref()?;
    if initializer.diverge.is_some()
        || binding.mutability.is_some()
        || binding.subpat.is_some()
        || !local_reference(result, &binding.ident)
        || test.else_branch.is_some()
    {
        return None;
    }
    let reaches_true = match test.cond.as_ref() {
        Expr::Unary(condition)
            if matches!(condition.op, syn::UnOp::Not(_))
                && local_reference(&condition.expr, &binding.ident) =>
        {
            true
        }
        condition if local_reference(condition, &binding.ident) => false,
        _ => return None,
    };
    let site = block_terminal(&test.then_branch)?;
    (site.kind == "UNEXPECTED").then_some((reaches_true, site))
}

fn bool_literal(expr: &Expr) -> Option<bool> {
    match expr {
        Expr::Lit(lit) => match &lit.lit {
            syn::Lit::Bool(value) => Some(value.value),
            _ => None,
        },
        Expr::Block(block) => match block.block.stmts.as_slice() {
            [Stmt::Expr(result, None)] => bool_literal(result),
            _ => None,
        },
        Expr::Paren(paren) => bool_literal(&paren.expr),
        _ => None,
    }
}

fn checked_bool(expr: &Expr) -> Option<(bool, Site)> {
    match expr {
        Expr::Paren(paren) => checked_bool(&paren.expr),
        Expr::If(branch) => {
            let (_, other) = branch.else_branch.as_ref()?;
            let [Stmt::Expr(then_expr, None)] = branch.then_branch.stmts.as_slice() else {
                return None;
            };
            if let (Some(value), Some(site)) = (bool_literal(then_expr), terminal(other)) {
                return (site.kind == "UNEXPECTED").then_some((value, site));
            }
            if let (Some(site), Some(value)) = (terminal(then_expr), bool_literal(other)) {
                return (site.kind == "UNEXPECTED").then_some((value, site));
            }
            // An else-if chain has the same forced Boolean outcome only
            // when its ordinary arms return the exact same constant.
            let value = bool_literal(then_expr)?;
            let (nested_value, site) = checked_bool(other)?;
            (value == nested_value).then_some((value, site))
        }
        Expr::Block(block) => {
            if let [Stmt::Expr(value, None)] = block.block.stmts.as_slice() {
                return checked_bool(value);
            }
            let [Stmt::Expr(Expr::Call(call), Some(_)), Stmt::Expr(Expr::Lit(result), None)] =
                block.block.stmts.as_slice()
            else {
                return checked_local(&block.block.stmts);
            };
            let Expr::Path(callee) = call.func.as_ref() else {
                return None;
            };
            let names = callee
                .path
                .segments
                .iter()
                .map(|part| part.ident.to_string())
                .collect::<Vec<_>>();
            if names != ["normalizer_feedback", "expect_condition"] || call.args.len() != 3 {
                return None;
            }
            let Expr::Lit(expected) = &call.args[1] else {
                return None;
            };
            let Expr::Lit(reason) = &call.args[2] else {
                return None;
            };
            let (syn::Lit::Bool(expected), syn::Lit::Bool(result), syn::Lit::Str(reason)) =
                (&expected.lit, &result.lit, &reason.lit)
            else {
                return None;
            };
            if expected.value != result.value
                || !reason.value().starts_with("coverage blind spot: ")
            {
                return None;
            }
            Some((
                expected.value,
                Site {
                    kind: "UNEXPECTED",
                    span: call.span(),
                    name: "normalizer_feedback::expect_condition".into(),
                    direct: false,
                },
            ))
        }
        _ => None,
    }
}

fn coords(span: Span) -> String {
    let (s, e) = (span.start(), span.end());
    format!("{}\t{}\t{}\t{}", s.line, s.column + 1, e.line, e.column + 1)
}
struct Scanner<'f>(&'f str);
impl Scanner<'_> {
    fn emit(&self, map: &str, loc: Span, s: &Site) {
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            self.0,
            map,
            coords(loc),
            coords(s.span),
            s.kind,
            s.name
        );
    }
    fn syntax(&self, form: &str, location: Span, extent: Span) {
        self.emit(
            form,
            location,
            &Site {
                kind: "SYNTAX",
                span: extent,
                name: form.into(),
                direct: false,
            },
        );
    }

    fn pattern(&self, mapping: &str, pattern: &syn::Pat, site: &Site) {
        match pattern {
            syn::Pat::Type(ascribed) => self.pattern(mapping, &ascribed.pat, site),
            syn::Pat::Ident(binding) if binding.subpat.is_some() => {
                self.emit(mapping, pattern.span(), site);
                self.emit(mapping, binding.ident.span(), site);
            }
            _ => self.emit(mapping, pattern.span(), site),
        }
    }

    fn condition(&self, map: &str, expr: &Expr, s: &Site) {
        match expr {
            Expr::Paren(p) => self.condition(map, &p.expr, s),
            Expr::Let(e) => self.pattern(map, &e.pat, s),
            _ => self.emit(map, expr.span(), s),
        }
    }
}
impl<'ast> Visit<'ast> for Scanner<'_> {
    fn visit_block(&mut self, node: &'ast Block) {
        if let Some(site) = block_terminal(node) {
            self.emit("panic-block", node.span(), &site);
        }
        visit::visit_block(self, node);
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        if node.sig.constness.is_none() {
            self.syntax("rust-runtime-body", node.block.span(), node.block.span());
        }
        if let Some(site) = block_terminal(&node.block) {
            self.emit("panic-function", node.span(), &site);
        }
        visit::visit_item_fn(self, node);
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if node.sig.constness.is_none() {
            self.syntax("rust-runtime-body", node.block.span(), node.block.span());
        }
        if let Some(site) = block_terminal(&node.block) {
            self.emit("panic-function", node.span(), &site);
        }
        visit::visit_impl_item_fn(self, node);
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        if node.sig.constness.is_none() {
            if let Some(body) = &node.default {
                self.syntax("rust-runtime-body", body.span(), body.span());
            }
        }
        visit::visit_trait_item_fn(self, node);
    }

    fn visit_macro(&mut self, node: &'ast Macro) {
        if last(&node.path) == "matches" {
            self.syntax("rust-matches-head", node.path.span(), node.span());
            let parser = |input: syn::parse::ParseStream<'_>| -> syn::Result<_> {
                let value: Expr = input.parse()?;
                input.parse::<Token![,]>()?;
                let pattern = syn::Pat::parse_multi_with_leading_vert(input)?;
                let guard = if input.peek(Token![if]) {
                    input.parse::<Token![if]>()?;
                    Some(input.parse::<Expr>()?)
                } else {
                    None
                };
                input.parse::<Option<Token![,]>>()?;
                Ok((value, pattern, guard))
            };
            if let Ok((value, pattern, guard)) = parser.parse2(node.tokens.clone()) {
                self.syntax("rust-pattern", pattern.span(), pattern.span());
                self.visit_expr(&value);
                if let Some(guard) = guard {
                    self.visit_expr(&guard);
                }
            }
        }
        if let Some(s) = macro_site(node) {
            self.emit(
                if s.direct { "terminal" } else { "conditional" },
                s.span,
                &s,
            );
            let names: Vec<_> = node
                .path
                .segments
                .iter()
                .map(|x| x.ident.to_string())
                .collect();
            if names.first().is_some_and(|x| x == "normalizer_feedback") && names.len() == 2 {
                let index = match s.name.as_str() {
                    "assert_invariant" => 1,
                    "assert_eq_invariant" => 2,
                    _ => 0,
                };
                if index != 0 {
                    let parser = Punctuated::<Expr, Token![,]>::parse_terminated;
                    if let Ok(args) = parser.parse2(node.tokens.clone()) {
                        for expression in args.iter().take(index) {
                            self.visit_expr(expression);
                        }
                        if let Some(Expr::Lit(lit)) = args.iter().nth(index) {
                            if matches!(lit.lit, syn::Lit::Str(_)) {
                                self.emit("panic-message", lit.span(), &s);
                            }
                        }
                    }
                }
            }
        }
        visit::visit_macro(self, node);
    }
    fn visit_expr(&mut self, node: &'ast Expr) {
        if let Some((expected, proof)) = checked_bool(node) {
            self.emit(
                if expected {
                    "checked-bool-false"
                } else {
                    "checked-bool-true"
                },
                node.span(),
                &proof,
            );
        }
        if !matches!(node, Expr::Macro(_)) {
            if let Some(s) = expr_site(node) {
                self.emit(
                    if s.direct { "terminal" } else { "conditional" },
                    s.span,
                    &s,
                );
            }
        }
        visit::visit_expr(self, node);
    }
    fn visit_local(&mut self, node: &'ast Local) {
        if let Some(site) = node.init.as_ref().and_then(|init| terminal(&init.expr)) {
            self.emit("panic-local", node.span(), &site);
        }
        if let Some((_, expr)) = node.init.as_ref().and_then(|i| i.diverge.as_ref()) {
            if let Some(s) = terminal(expr) {
                self.pattern("let-false", &node.pat, &s);
            }
        }
        visit::visit_local(self, node);
    }
    fn visit_expr_if(&mut self, node: &'ast syn::ExprIf) {
        if let Some(s) = block_terminal(&node.then_branch) {
            self.condition("if-true", &node.cond, &s);
        }
        if let Some((_, expr)) = &node.else_branch {
            if let Some(s) = terminal(expr) {
                self.condition("if-false", &node.cond, &s);
            }
        }
        visit::visit_expr_if(self, node);
    }
    fn visit_expr_match(&mut self, node: &'ast syn::ExprMatch) {
        self.syntax("rust-match-head", node.match_token.span, node.span());
        visit::visit_expr_match(self, node);
    }

    fn visit_expr_try(&mut self, node: &'ast syn::ExprTry) {
        self.syntax("rust-try", node.question_token.span, node.expr.span());
        visit::visit_expr_try(self, node);
    }
    fn visit_arm(&mut self, node: &'ast syn::Arm) {
        self.syntax("rust-pattern", node.pat.span(), node.pat.span());
        if node.guard.is_none()
            && matches!(node.body.as_ref(), Expr::Block(body) if body.block.stmts.is_empty())
        {
            self.syntax("rust-empty-arm", node.span(), node.span());
        }
        if let Some(s) = terminal(&node.body) {
            if let Some((_, guard)) = &node.guard {
                self.condition("match-guard", guard, &s);
            } else {
                self.emit("match-arm", node.pat.span(), &s);
            }
        }
        visit::visit_arm(self, node);
    }
}
fn test_configuration(meta: &syn::Meta, enabled: bool) -> bool {
    match meta {
        syn::Meta::Path(path) => enabled && (path.is_ident("test") || path.is_ident("doctest")),
        syn::Meta::List(list) => {
            let enabled = enabled ^ list.path.is_ident("not");
            list.parse_args_with(Punctuated::<syn::Meta, Token![,]>::parse_terminated)
                .is_ok_and(|items| items.iter().any(|item| test_configuration(item, enabled)))
        }
        syn::Meta::NameValue(_) => false,
    }
}

fn test_attribute(meta: &syn::Meta) -> bool {
    if matches!(
        last(meta.path()).as_str(),
        "test" | "rstest" | "test_case" | "test_matrix"
    ) {
        return true;
    }
    let syn::Meta::List(list) = meta else {
        return false;
    };
    if list.path.is_ident("cfg") {
        return test_configuration(meta, true);
    }
    if list.path.is_ident("cfg_attr") {
        return list
            .parse_args_with(Punctuated::<syn::Meta, Token![,]>::parse_terminated)
            .is_ok_and(|items| {
                items
                    .first()
                    .is_some_and(|cfg| test_configuration(cfg, true))
                    || items.iter().skip(1).any(test_attribute)
            });
    }
    false
}

#[derive(Default)]
struct TestAttributes {
    lines: Vec<usize>,
    doc_fence: Option<char>,
}

impl<'ast> Visit<'ast> for TestAttributes {
    fn visit_attribute(&mut self, attribute: &'ast syn::Attribute) {
        if test_attribute(&attribute.meta) {
            self.lines.push(attribute.span().start().line);
        }
        if !attribute.path().is_ident("doc") {
            self.doc_fence = None;
            return;
        }
        let syn::Meta::NameValue(doc) = &attribute.meta else {
            return;
        };
        let Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(doc),
            ..
        }) = &doc.value
        else {
            return;
        };
        for line in doc.value().lines().map(str::trim_start) {
            let Some(marker) = line.chars().next().filter(|c| matches!(c, '`' | '~')) else {
                continue;
            };
            let info = line.trim_start_matches(marker);
            if line.len() - info.len() < 3 || self.doc_fence.is_some_and(|open| open != marker) {
                continue;
            }
            if self.doc_fence.take().is_some() {
                continue;
            }
            self.doc_fence = Some(marker);
            let first = info.trim().split([',', ' ', '\t']).next().unwrap_or("");
            if matches!(
                first,
                "" | "rust" | "no_run" | "should_panic" | "compile_fail"
            ) {
                self.lines.push(attribute.span().start().line);
            }
        }
    }
}

fn main() {
    let mut paths = std::env::args().skip(1).peekable();
    let check_tests = paths
        .next_if(|arg| arg == "--check-no-unit-tests")
        .is_some();
    let mut has_tests = false;
    for path in paths {
        match syn::parse_file(&std::fs::read_to_string(&path).unwrap()) {
            Ok(file) if check_tests => {
                let mut attributes = TestAttributes::default();
                attributes.visit_file(&file);
                for line in attributes.lines {
                    eprintln!("{path}:{line}：Rust 测试属性、测试构建配置或可运行的文档测试");
                    has_tests = true;
                }
            }
            Ok(file) => Scanner(&path).visit_file(&file),
            Err(err) => {
                eprintln!("{path}: {err}");
                std::process::exit(1);
            }
        }
    }
    if has_tests {
        std::process::exit(1);
    }
}
