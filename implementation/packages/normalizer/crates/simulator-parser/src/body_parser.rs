//! 方法体解析：Java 语句/表达式 → AST。
//!
//! 设计原则：
//! - 手写递归下降 + 表达式优先级爬升（precedence climbing）
//! - 解析失败 → ParseError，不静默跳过
//! - 复用 parser.rs 的 Parser struct 和 helper（通过 pub(crate)）

use crate::ast::*;
use crate::parser::{
    parse_array_type_suffix, parse_creation_type, parse_type, ParseError, Parser, TransferTargets,
};
use normalizer_feedback::Invariant as _;
use normalizer_feedback::{raise, PanicKind::Unexpected};

pub(crate) enum BodyContext {
    InstanceMethod,
    Static,
    InstanceInitializer,
}

pub(crate) fn parse_method_body_text(
    mut p: Parser<'_>,
    context: BodyContext,
) -> Result<Vec<JavaStatement>, ParseError> {
    p.static_context = matches!(context, BodyContext::Static);
    p.instance_initializer_context = matches!(context, BodyContext::InstanceInitializer);
    p.parse_statements_until_end()
}

pub(crate) fn parse_constructor_body_text(
    mut p: Parser<'_>,
    implicit_object_parent: bool,
) -> Result<Vec<JavaStatement>, ParseError> {
    let mut body = Vec::new();
    let mut seen_invocation = false;
    loop {
        p.skip_ws();
        if p.peek().is_none() {
            break;
        }
        let at = p.pos;
        let same_class = p.eat_keyword("this");
        let superclass = !same_class && p.eat_keyword("super");
        p.skip_ws();
        if (same_class || superclass) && p.peek() == Some(b'(') {
            p.reject_after_direct_transfer(&body)?;
            if seen_invocation {
                return Err(p.err_at(
                    at,
                    "[JAVA-CONSTRUCTOR-DELEGATION] duplicate explicit constructor invocation",
                ));
            }
            let args = p.parse_arg_list()?;
            p.require_semicolon("explicit constructor invocation")?;
            if superclass && implicit_object_parent && !args.is_empty() {
                return Err(p.err(
                    "[JAVA-CONSTRUCTOR-DELEGATION] Object has only a zero-argument constructor",
                ));
            }
            body.push(if same_class {
                JavaStatement::ThisConstructor(args)
            } else if implicit_object_parent {
                JavaStatement::ObjectSuperConstructor
            } else {
                JavaStatement::SuperConstructor(args)
            });
            seen_invocation = true;
        } else {
            p.pos = at;
            let statement = p.parse_statement(&mut body)?;
            body.push(statement);
        }
    }
    Ok(body)
}

impl<'a> Parser<'a> {
    /// 解析语句列表直到输入结束（用于方法体顶层）。
    pub(crate) fn parse_statements_until_end(&mut self) -> Result<Vec<JavaStatement>, ParseError> {
        let mut out = Vec::new();
        loop {
            self.skip_ws();
            if self.peek().is_none() {
                break;
            }
            let stmt = self.parse_statement(&mut out)?;
            out.push(stmt);
        }
        Ok(out)
    }

    fn parse_braced_statements(&mut self) -> Result<Vec<JavaStatement>, ParseError> {
        self.skip_ws();
        let body_at = self.pos + 1;
        let text = self.skip_balanced_braces()?;
        let mut body = self.body_fragment(text, body_at);
        body.parse_statements_until_end()
            .map_err(|error| self.rebase_slice(body_at, error))
    }

    fn with_transfer_targets<T>(
        &mut self,
        targets: TransferTargets,
        parse: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        let outer = std::mem::replace(&mut self.transfer_targets, targets);
        let result = parse(self);
        self.transfer_targets = outer;
        result
    }

    fn reject_after_direct_transfer(&self, earlier: &[JavaStatement]) -> Result<(), ParseError> {
        use JavaStatement::*;
        let transfer = match earlier.last() {
            Some(Return(_)) => "return",
            Some(Throw(_)) => "throw",
            Some(LoopBreak | ScopedLoopBreak | SwitchBreak) => "break",
            Some(LoopContinue | ScopedLoopContinue) => "continue",
            _ => return Ok(()),
        };
        Err(self.err(&format!(
            "[JAVA-UNREACHABLE-STATEMENT] statement after unconditional {transfer}"
        )))
    }

    /// Return the last statement from this source position. A local declaration
    /// with commas inserts earlier declarators into the same statement list.
    fn parse_statement(
        &mut self,
        earlier: &mut Vec<JavaStatement>,
    ) -> Result<JavaStatement, ParseError> {
        self.skip_ws();
        self.reject_after_direct_transfer(earlier)?;

        if let Some(start) = self.local_ir_start() {
            let opener = self.pos;
            self.skip_block_comment()?;
            let source = &self.source[start..self.pos - 2];
            let directive = normalizer_ir::local::parse(source, self.official_n)
                .map_err(|error| self.directive_error(opener, error))?;
            return Ok(JavaStatement::LocalIr(directive));
        }

        // Java empty statement: a standalone `;` is a legal no-op.
        if self.eat_char(b';') {
            return Ok(JavaStatement::Block(Vec::new()));
        }

        // 块语句 { ... }
        if self.peek() == Some(b'{') {
            return Ok(JavaStatement::Block(self.parse_braced_statements()?));
        }

        // 关键字分发
        if self.eat_keyword("if") {
            return self.parse_if();
        }
        if self.eat_keyword("while") {
            return self.parse_while();
        }
        if self.eat_keyword("for") {
            return self.parse_for_or_foreach();
        }
        if self.eat_keyword("return") {
            if self.instance_initializer_context {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:161:50", None, None)
            }
            return self.parse_return();
        }
        if self.eat_keyword("throw") {
            return self.parse_throw();
        }
        if self.eat_keyword("try") {
            return self.parse_try();
        }
        let synchronized_at = self.pos;
        if self.eat_keyword("synchronized") {
            return Err(self.err_at(
                synchronized_at,
                "[JAVA-MONITOR] synchronized block requires explicit preprocessing",
            ));
        }
        if self.eat_keyword("switch") {
            return self.parse_switch(false);
        }
        if self.eat_keyword("do") {
            return self.parse_do_while();
        }
        if self.eat_keyword("assert") {
            return Err(self.err("assert requires explicit preprocessing"));
        }
        let jump_at = self.pos;
        for (keyword, statement, has_target) in [
            (
                "break",
                JavaStatement::LoopBreak,
                self.transfer_targets != TransferTargets::None,
            ),
            (
                "continue",
                JavaStatement::LoopContinue,
                self.transfer_targets == TransferTargets::Loop,
            ),
        ] {
            if self.eat_keyword(keyword) {
                if !self.eat_char(b';') {
                    return Err(self.err_at(jump_at,
                        "[JAVA-LOOP-CONTROL] labeled or malformed loop transfer requires explicit preprocessing"));
                }
                if !has_target {
                    return Err(self.err_at(
                        jump_at,
                        &format!("[JAVA-LOOP-CONTROL] {keyword} has no enclosing transfer target"),
                    ));
                }
                return Ok(statement);
            }
        }
        // 尝试变量声明：Type name ... 或 Type name = expr;
        let save = self.pos;
        if let Some((first, mut rest)) = self.try_parse_vardecl()? {
            if let Some(last) = rest.pop() {
                earlier.push(first);
                earlier.extend(rest);
                return Ok(last);
            }
            return Ok(first);
        }
        self.pos = save;

        // 否则是表达式语句（含赋值）
        let expr = self.parse_expression()?;
        self.finish_expression_statement(expr)
    }

    fn finish_expression_statement(&mut self, expr: JavaExpr) -> Result<JavaStatement, ParseError> {
        self.skip_ws();
        // 赋值表达式在 statement 位置仍归一为 JavaStatement::Assign，
        // 让 loop lift / 静态分析等 statement-level 语义继续看到赋值信号。
        if let JavaExpr::Assign {
            target,
            value,
            is_compound,
        } = expr
        {
            self.require_semicolon("assignment")?;
            return Ok(JavaStatement::Assign {
                target: *target,
                value: *value,
                is_compound,
            });
        }
        self.require_semicolon("expression statement")?;
        Ok(JavaStatement::ExprStmt(expr))
    }

    fn compound_assign_ops() -> &'static [(&'static str, JavaBinOp)] {
        &[
            ("+=", JavaBinOp::Add),
            ("-=", JavaBinOp::Sub),
            ("*=", JavaBinOp::Mul),
            ("/=", JavaBinOp::Div),
            ("%=", JavaBinOp::Mod),
            ("&=", JavaBinOp::EagerAnd),
            ("|=", JavaBinOp::EagerOr),
            ("^=", JavaBinOp::EagerXor),
        ]
    }

    fn is_at_compound_assign_op(&mut self) -> bool {
        self.skip_ws();
        Self::compound_assign_ops()
            .iter()
            .any(|(sym, _)| self.starts_with(sym))
    }

    fn try_compound_assign_op(&mut self) -> Option<JavaBinOp> {
        self.skip_ws();
        for (sym, op) in Self::compound_assign_ops() {
            if self.starts_with(sym) {
                self.pos += sym.len();
                return Some(*op);
            }
        }
        None
    }

    fn parse_if(&mut self) -> Result<JavaStatement, ParseError> {
        self.require_delimiter(b'(', "expected '(' after 'if'")?;
        let condition = self.parse_expression()?;
        self.require_delimiter(b')', "expected ')' after if condition")?;
        let then_body = self.parse_single_or_block()?;
        self.skip_ws();
        let else_body = if self.eat_keyword("else") {
            Some(self.parse_single_or_block()?)
        } else {
            None
        };
        Ok(JavaStatement::If {
            cond: condition,
            then_block: then_body,
            else_block: else_body,
        })
    }

    fn parse_switch(&mut self, returning_value: bool) -> Result<JavaStatement, ParseError> {
        self.require_delimiter(b'(', "expected '(' after switch")?;
        let selector = self.parse_expression()?;
        self.require_delimiter(b')', "expected ')' after switch selector")?;
        self.require_delimiter(b'{', "expected switch body")?;
        let mut cases = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut seen_reference = std::collections::BTreeSet::new();
        let mut seen_members = std::collections::BTreeSet::new();
        let mut default = None;
        let mut default_accepts_null = false;
        let mut rule_style = None;
        let mut continues = Vec::new();
        let mut default_position = None;
        while !self.eat_char(b'}') {
            if default_accepts_null {
                return Err(self.err("[JAVA-SWITCH] case null, default must be the last switch group"));
            }
            let labels = if self.eat_keyword("case") {
                let mut group = Vec::new();
                let mut combined_default = false;
                loop {
                    if self.eat_keyword("default") {
                        return Err(self.err("[JAVA-SWITCH] default cannot follow case directly"));
                    }
                    group.push(self.parse_switch_label(
                        &mut seen,
                        &mut seen_reference,
                        &mut seen_members,
                    )?);
                    if !self.eat_char(b',') {
                        break;
                    }
                    if self.eat_keyword("default") {
                        if !matches!(group.as_slice(), [JavaExpr::Lit(JavaLit::Null)]) {
                            return Err(self.err("[JAVA-SWITCH] default may share a case label only after null"));
                        }
                        if default.is_some() {
                            return Err(self.err("[JAVA-SWITCH] duplicate default label"));
                        }
                        combined_default = true;
                        break;
                    }
                }
                if combined_default {
                    default_accepts_null = true;
                    None
                } else {
                    if group.len() > 1
                        && group.iter().any(|label| matches!(label, JavaExpr::Lit(JavaLit::Null)))
                    {
                        return Err(self.err("[JAVA-SWITCH] null cannot share a case label except with default"));
                    }
                    Some(group)
                }
            } else if self.eat_keyword("default") {
                if default.is_some() {
                    return Err(self.err("[JAVA-SWITCH] duplicate default label"));
                }
                None
            } else {
                return Err(self.err("[JAVA-SWITCH] expected case or default label"));
            };
            self.skip_ws();
            let arrow = self.starts_with("->");
            if arrow {
                self.pos += 2;
            } else {
                self.require_delimiter(b':', "expected ':' or '->' after switch label")?;
            }
            if rule_style.is_some_and(|previous| previous != arrow) {
                return Err(self.err("[JAVA-SWITCH] cannot mix ':' and '->' switch groups"));
            }
            rule_style = Some(arrow);
            let targets = match (returning_value, self.transfer_targets) {
                (true, _) => TransferTargets::None,
                (false, TransferTargets::Loop) => TransferTargets::Loop,
                (false, _) => TransferTargets::Switch,
            };
            let (mut body, enters_next) = self.with_transfer_targets(targets, |parser| {
                if returning_value && arrow {
                    Ok((parser.parse_return_switch_rule()?, false))
                } else if returning_value {
                    parser.parse_switch_value_body(false)
                } else if arrow {
                    Ok((parser.parse_switch_rule()?, false))
                } else {
                    parser.parse_switch_colon_group()
                }
            })?;
            bind_switch_breaks(&mut body);
            if let Some(labels) = labels {
                cases.push((labels, body));
            } else {
                default = Some(body);
                default_position = Some(continues.len());
            }
            continues.push(enters_next);
        }
        if returning_value {
            if default.is_none() && seen_members.is_empty() {
                return Err(self.err(
                    "[JAVA-SWITCH-EXPR] constant-label switch expression must be exhaustive with default"
                ));
            }
            if continues.last() == Some(&true) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:369:48", None, None)
            }
            if !cases
                .iter()
                .map(|(_, body)| body)
                .chain(default.iter())
                .any(|body| matches!(body.last(), Some(JavaStatement::Return(Some(_)))))
            {
                return Err(self.err("[JAVA-SWITCH-EXPR] switch expression has no result arm"));
            }
        }
        let fall_through = (rule_style == Some(false)).then_some(SwitchFallThrough {
            default_position,
            continues,
        });
        Ok(JavaStatement::Switch {
            selector,
            cases,
            default: default.unwrap_or_default(),
            default_accepts_null,
            fall_through,
            yields_value: returning_value,
        })
    }

    fn parse_switch_label(
        &mut self,
        seen: &mut std::collections::BTreeSet<i32>,
        seen_reference: &mut std::collections::BTreeSet<Option<Vec<u16>>>,
        seen_members: &mut std::collections::BTreeSet<String>,
    ) -> Result<JavaExpr, ParseError> {
        let expression = self.parse_expression()?;
        if let JavaExpr::Ident(name) = &expression {
            if !seen_members.insert(name.clone()) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:402:51", None, None)
            }
            return Ok(expression);
        }
        let reference = match &expression {
            JavaExpr::Lit(JavaLit::Str(text)) => Some(Some(text.encode_utf16().collect())),
            JavaExpr::Lit(JavaLit::StrUnits(units)) => Some(Some(units.clone())),
            JavaExpr::Lit(JavaLit::Null) => Some(None),
            _ => None,
        };
        if let Some(reference) = reference {
            if !seen_reference.insert(reference) {
                return Err(self.err("[JAVA-SWITCH] duplicate case label"));
            }
            Ok(expression)
        } else {
            let key = Self::fold_int_switch_label(&expression).ok_or_else(|| normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:419:78", None, None))?;
            if !seen.insert(key) {
                return Err(self.err("[JAVA-SWITCH] duplicate case label"));
            }
            Ok(JavaExpr::Lit(JavaLit::Int(key)))
        }
    }

    // Admit the arithmetic constant forms whose Java int operations
    // and exact business integer operations agree at every subterm.
    // Out-of-range subterms are not treated as different case labels.
    fn fold_int_switch_label(expression: &JavaExpr) -> Option<i32> {
        use JavaBinOp::{Add, Div, Mul, Sub};
        match expression {
            JavaExpr::Lit(JavaLit::Int(value)) => Some(*value),
            JavaExpr::Lit(JavaLit::Char(value)) => Some(i32::from(*value)),
            JavaExpr::UnaryOp {
                op: JavaUnaryOp::Neg,
                operand,
            } => Self::fold_int_switch_label(operand)?.checked_neg(),
            JavaExpr::BinOp { op, left, right } => {
                let left = Self::fold_int_switch_label(left)?;
                let right = Self::fold_int_switch_label(right)?;
                match op {
                    Add => left.checked_add(right),
                    Sub => left.checked_sub(right),
                    Mul => left.checked_mul(right),
                    Div => left.checked_div(right),
                    _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:448:26", None, None),
                }
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:451:18", None, None),
        }
    }

    // In a direct return context each proved value arm can exit the same
    // method frame. It is never a source return *inside* an arm; such a
    // return would illegally cross the switch-expression boundary.
    fn parse_return_switch_rule(&mut self) -> Result<Vec<JavaStatement>, ParseError> {
        if self.eat_char(b'{') {
            return self.parse_switch_value_body(true).map(|(body, _)| body);
        }
        if self.eat_keyword("throw") {
            return Ok(vec![self.parse_throw()?]);
        }
        let value = self.parse_expression()?;
        self.require_semicolon("switch arm result")?;
        Ok(vec![JavaStatement::Return(Some(value))])
    }

    fn parse_switch_value_body(
        &mut self,
        braced_arm: bool,
    ) -> Result<(Vec<JavaStatement>, bool), ParseError> {
        fn arm_statement(statement: &JavaStatement) -> bool {
            use JavaStatement::*;
            match statement {
                VarDecl { .. } | Assign { .. } | ExprStmt(_) | Throw(_) => true,
                Block(statements) => statements.iter().all(arm_statement),
                If { then_block, else_block, .. } => {
                    ({ normalizer_feedback::expect_condition(then_block.iter().all(arm_statement), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:480:21"); true })
                        && else_block.as_deref().unwrap_or_default().iter().all(arm_statement)
                }
                _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:483:22", None, None),
            }
        }

        let mut body = Vec::new();
        loop {
            if braced_arm && self.eat_char(b'}') {
                return Err(self.err("[JAVA-SWITCH-EXPR] arm block must yield a value or throw"));
            }
            if !braced_arm && self.at_switch_group_end() {
                return Ok((body, true));
            }
            let end_diagnostic = if self.eat_keyword("yield") {
                let value = self.parse_expression()?;
                self.require_semicolon("switch yield value")?;
                body.push(JavaStatement::Return(Some(value)));
                "expected arm end after switch yield"
            } else {
                let statement = self.parse_statement(&mut body)?;
                if !arm_statement(&statement) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:502:47", None, None)
                }
                body.push(statement);
                "expected arm end after switch throw"
            };
            if JavaStatement::block_can_complete(&body) == Some(false) {
                if braced_arm {
                    self.require_delimiter(b'}', end_diagnostic)?;
                } else if !self.at_switch_group_end() {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:511:55", None, None)
                }
                return Ok((body, false));
            }
        }
    }

    fn parse_switch_rule(&mut self) -> Result<Vec<JavaStatement>, ParseError> {
        self.skip_ws();
        if self.peek() == Some(b'{') {
            return self.parse_braced_statements();
        }
        if self.eat_keyword("throw") {
            return Ok(vec![self.parse_throw()?]);
        }
        use JavaUnaryOp::{PostDec, PostInc, PreDec, PreInc};
        match self.parse_expression()? {
            expr @ (JavaExpr::Assign { .. } | JavaExpr::MethodCall { .. }) => Ok(vec![self.finish_expression_statement(expr)?]),
            JavaExpr::New { .. } | JavaExpr::UnaryOp { op: PreInc | PreDec | PostInc | PostDec, .. } => raise(Unexpected, "unobserved switch statement expression R499", None, None),
            _ => Err(self.err("[JAVA-SWITCH] arrow in a switch statement requires a block, throw or statement expression")),
        }
    }

    fn at_switch_group_end(&mut self) -> bool {
        self.skip_ws();
        let next = self.pos;
        let boundary =
            self.peek() == Some(b'}') || self.eat_keyword("case") || self.eat_keyword("default");
        self.pos = next;
        boundary
    }

    fn parse_switch_colon_group(&mut self) -> Result<(Vec<JavaStatement>, bool), ParseError> {
        let mut body = Vec::new();
        let mut breaks = false;
        loop {
            if self.at_switch_group_end() {
                break;
            }
            if self.eat_keyword("break") {
                self.reject_after_direct_transfer(&body)?;
                self.require_semicolon("switch break")?;
                breaks = true;
                break;
            }
            let statement = self.parse_statement(&mut body)?;
            body.push(statement);
        }
        fn exits(statement: &JavaStatement) -> bool {
            match statement {
                JavaStatement::Return(_) | JavaStatement::Throw(_) => true,
                JavaStatement::Block(body) => body.last().is_some_and(exits),
                JavaStatement::If {
                    then_block,
                    else_block: Some(other),
                    ..
                } => then_block.last().is_some_and(exits) && other.last().is_some_and(exits),
                _ => false,
            }
        }
        self.skip_ws();
        let enters_next = !breaks && self.peek() != Some(b'}') && !body.last().is_some_and(exits);
        Ok((body, enters_next))
    }

    fn parse_do_while(&mut self) -> Result<JavaStatement, ParseError> {
        let mut body =
            self.with_transfer_targets(TransferTargets::Loop, Self::parse_single_or_block)?;
        if !self.eat_keyword("while") {
            return Err(self.err("[JAVA-POST-TEST-LOOP] expected while after do body"));
        }
        self.require_delimiter(b'(', "expected '(' after 'while'")?;
        let cond = self.parse_expression()?;
        self.require_delimiter(b')', "expected ')' after do-while condition")?;
        self.require_delimiter(b';', "expected ';' after do-while condition")?;
        bind_loop_exits(&mut body);
        Ok(JavaStatement::DoWhile { cond, body })
    }

    fn parse_while(&mut self) -> Result<JavaStatement, ParseError> {
        self.require_delimiter(b'(', "expected '(' after 'while'")?;
        let condition = self.parse_expression()?;
        self.require_delimiter(b')', "expected ')' after while condition")?;
        let mut body =
            self.with_transfer_targets(TransferTargets::Loop, Self::parse_single_or_block)?;
        bind_loop_exits(&mut body);
        Ok(JavaStatement::While {
            cond: condition,
            body,
        })
    }

    fn parse_for_or_foreach(&mut self) -> Result<JavaStatement, ParseError> {
        self.require_delimiter(b'(', "expected '(' after 'for'")?;
        let head_start = self.pos;
        // 尝试识别 for-each: Type name : expr
        if let Some(fe) = self.try_parse_foreach_head()? {
            let header = self.source[head_start..self.pos - 1].into();
            let mut body =
                self.with_transfer_targets(TransferTargets::Loop, Self::parse_single_or_block)?;
            bind_loop_exits(&mut body);
            return Ok(JavaStatement::ForEach {
                header,
                var_type: fe.0,
                var_name: fe.1,
                iterable: fe.2,
                body,
            });
        }

        // 普通 for: (init; cond; update) body
        let init: Option<Box<JavaStatement>> = {
            self.skip_ws();
            if self.peek() == Some(b';') {
                self.pos += 1;
                None
            } else {
                // init 可以是 vardecl 或 expression
                let stmt = if let Some((v, rest)) = self.try_parse_vardecl()? {
                    if rest.is_empty() {
                        v
                    } else {
                        JavaStatement::Block(std::iter::once(v).chain(rest).collect())
                    }
                } else {
                    let e = self.parse_expression()?;
                    self.skip_ws();
                    self.require_semicolon("for initializer")?;
                    JavaStatement::ExprStmt(e)
                };
                Some(Box::new(stmt))
            }
        };
        self.skip_ws();
        let condition = if self.peek() == Some(b';') {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.skip_ws();
        self.require_semicolon("for condition")?;
        self.skip_ws();
        let mut update = Vec::new();
        if self.peek() != Some(b')') {
            loop {
                update.push(self.parse_expression()?);
                self.skip_ws();
                if self.peek() != Some(b',') {
                    break;
                }
                self.pos += 1;
            }
        }
        self.require_delimiter(b')', "expected ')' after for clauses")?;
        let header = self.source[head_start..self.pos - 1].into();
        let mut body =
            self.with_transfer_targets(TransferTargets::Loop, Self::parse_single_or_block)?;
        bind_loop_exits(&mut body);
        Ok(JavaStatement::For {
            header,
            init,
            cond: condition,
            update,
            body,
        })
    }

    // Parse the shared `Type identifier` prefix without committing until the
    // caller recognizes its declaration-specific suffix. An expression may
    // legally start with type-like tokens, so a miss must restore the cursor.
    fn declaration_head<T>(
        &mut self,
        start: usize,
        suffix: impl FnOnce(&mut Self, JavaType, String) -> Option<T>,
    ) -> Option<T> {
        let head = (|| {
            let ty = parse_type(self)?;
            self.skip_ws();
            let name = self.read_ident()?;
            self.skip_ws();
            suffix(self, ty, name)
        })();
        if head.is_none() {
            self.pos = start;
        }
        head
    }

    fn try_parse_foreach_head(
        &mut self,
    ) -> Result<Option<(JavaType, String, JavaExpr)>, ParseError> {
        let start = self.pos;
        self.skip_ws();
        self.eat_keyword("final");
        let Some((var_type, var_name)) =
            self.declaration_head(start, |p, ty, name| p.eat_char(b':').then_some((ty, name)))
        else {
            return Ok(None);
        };
        self.require_local_binding_name(&var_name)?;
        let iterable = self.parse_expression()?;
        self.require_delimiter(b')', "expected ')' after for-each")?;
        Ok(Some((var_type, var_name, iterable)))
    }

    fn parse_return(&mut self) -> Result<JavaStatement, ParseError> {
        self.skip_ws();
        if self.eat_char(b';') {
            return Ok(JavaStatement::Return(None));
        }
        if self.eat_keyword("switch") {
            let statement = self.parse_switch(true)?;
            self.require_semicolon("returned switch expression")?;
            return Ok(statement);
        }
        let expr = self.parse_expression()?;
        self.skip_ws();
        self.require_semicolon("return value")?;
        Ok(JavaStatement::Return(Some(expr)))
    }

    fn parse_throw(&mut self) -> Result<JavaStatement, ParseError> {
        let expr = self.parse_expression()?;
        self.skip_ws();
        self.require_semicolon("throw expression")?;
        Ok(JavaStatement::Throw(expr))
    }

    fn parse_resource_header(&mut self) -> Result<JavaStatement, ParseError> {
        if {
            normalizer_feedback::expect_condition(!self.eat_keyword("final"), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:727:12");
            true
        } {
            let start = self.pos;
            if let Some(name) = self.read_ident() {
                self.eat_char(b';');
                self.skip_ws();
                if self.peek().is_none() {
                    self.require_local_binding_name(&name)?;
                    return Ok(JavaStatement::ExprStmt(JavaExpr::Ident(name)));
                }
            }
            self.pos = start;
        }
        let java_type =
            parse_type(self).ok_or_else(|| self.err("[JAVA-RESOURCE] expected resource type"))?;
        let name = self
            .read_ident()
            .ok_or_else(|| self.err("[JAVA-RESOURCE] expected resource binding"))?;
        self.require_local_binding_name(&name)?;
        self.require_delimiter(
            b'=',
            "[JAVA-RESOURCE] expected one initialized local resource",
        )?;
        let initializer = self.parse_expression()?;
        self.eat_char(b';');
        self.skip_ws();
        if self.peek().is_some() {
            normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:752:34", None, None)
        }
        Ok(JavaStatement::VarDecl {
            java_type,
            name,
            initializer: Some(initializer),
            is_final: true,
            nullable: None,
        })
    }

    fn parse_try(&mut self) -> Result<JavaStatement, ParseError> {
        self.skip_ws();
        let resource = if self.eat_char(b'(') {
            // Establish the header's closing delimiter before interpreting
            // its initializer. The protected block belongs to the statement.
            let header_at = self.pos;
            let header = self.skip_balanced_body(
                b'(',
                b')',
                "[JAVA-RESOURCE] expected ')' after the local resource",
            )?;
            let mut parser = self.body_fragment(header, header_at);
            let declaration = parser
                .parse_resource_header()
                .map_err(|error| self.rebase_slice(header_at, error))?;
            Some(Box::new(declaration))
        } else {
            None
        };
        let try_body = self.parse_braced_statements()?;

        let mut catches = Vec::new();
        loop {
            self.skip_ws();
            if !self.eat_keyword("catch") {
                break;
            }
            self.require_delimiter(b'(', "expected '(' after 'catch'")?;
            self.skip_ws();
            self.eat_keyword("final");
            let mut exception_classes = Vec::new();
            loop {
                let name = match parse_type(self) {
                    Some(JavaType::Class(name)) => name,
                    _ => return Err(self.err("catch requires an exception class name")),
                };
                exception_classes.push(name);
                if !self.eat_char(b'|') {
                    break;
                }
            }
            let var_name = self
                .read_ident()
                .ok_or_else(|| self.err("expected catch var name"))?;
            self.require_local_binding_name(&var_name)?;
            self.require_delimiter(b')', "expected ')' after catch clause")?;
            let body = self.parse_braced_statements()?;
            catches.push(CatchClause {
                exception_classes,
                var_name,
                body,
            });
        }

        self.skip_ws();
        let finally = if self.eat_keyword("finally") {
            Some(self.parse_braced_statements()?)
        } else {
            None
        };

        if resource.is_none() && catches.is_empty() && finally.is_none() {
            return Err(self.err("[JAVA-TRY] try requires a resource, a catch, or finally"));
        }

        Ok(JavaStatement::Try {
            resource,
            body: try_body,
            catches,
            finally_block: finally,
        })
    }

    fn parse_single_or_block(&mut self) -> Result<Vec<JavaStatement>, ParseError> {
        self.skip_ws();
        if self.peek() == Some(b'{') {
            self.parse_braced_statements()
        } else {
            let mut body = Vec::new();
            let stmt = self.parse_statement(&mut body)?;
            if matches!(stmt, JavaStatement::VarDecl { .. }) {
                return Err(
                    self.err("[JAVA-LOCAL-SCOPE] a controlled local declaration requires braces")
                );
            }
            body.push(stmt);
            Ok(body)
        }
    }

    /// 尝试解析变量声明 `Type name (= expr)?;` 或 `Type n1 = e1, n2 = e2;`。
    /// 失败时回退位置并返回 None。
    /// Parse an initializer expression for a variable declaration.
    ///
    /// Java allows an array initializer shorthand `{a, b, c}` only in variable
    /// declaration initializers and in annotation element values. When the
    /// declared type is an array and we see `{`, synthesize `new T[]{a,b,c}`
    /// (semantically equivalent to the shorthand form). This keeps parser
    /// accepting legal Java syntax without affecting normalized semantics.
    pub(crate) fn parse_initializer_expr(
        &mut self,
        declared_ty: &JavaType,
    ) -> Result<JavaExpr, ParseError> {
        self.skip_ws();
        if self.peek() == Some(b'{') {
            if let JavaType::Array(elem) = declared_ty {
                return self.parse_array_initializer(elem);
            }
        }
        self.parse_expression()
    }

    fn parse_optional_initializer(
        &mut self,
        ty: &JavaType,
    ) -> Result<Option<JavaExpr>, ParseError> {
        if !self.eat_char(b'=') {
            return Ok(None);
        }
        if let Some(lambda) = self.parse_local_lambda()? {
            return Ok(Some(lambda));
        }
        let start = self.pos;
        if let Some(receiver) = self.read_ident() {
            self.skip_ws();
            if self.starts_with("::") {
                self.pos += 2;
                let member = self.read_ident().ok_or_else(|| {
                    self.err("[JAVA-METHOD-REFERENCE] expected an instance method name")
                })?;
                return Ok(Some(JavaExpr::LocalBoundMethodReference {
                    receiver,
                    member,
                }));
            }
        }
        self.pos = start;

        self.parse_initializer_expr(ty).map(Some)
    }

    // Only local declaration initializers are admitted by this source lane.
    // In particular, a switch rule's -> is not a lambda delimiter here.
    fn parse_local_lambda(&mut self) -> Result<Option<JavaExpr>, ParseError> {
        let start = self.pos;
        let parameters = (|| {
            let mut parameters = Vec::new();
            if self.eat_char(b'(') {
                if !self.eat_char(b')') {
                    loop {
                        parameters.push(self.read_ident()?);
                        if self.eat_char(b')') {
                            break;
                        }
                        if !self.eat_char(b',') {
                            return None;
                        }
                    }
                }
            } else {
                parameters.push(self.read_ident()?);
            }
            self.skip_ws();
            self.starts_with("->").then_some(parameters)
        })();
        let Some(parameters) = parameters else {
            self.pos = start;
            return Ok(None);
        };
        self.pos += 2;
        for name in &parameters {
            self.require_local_binding_name(name)?;
        }
        self.skip_ws();
        let body = if self.peek() == Some(b'{') {
            let initializer = std::mem::replace(&mut self.instance_initializer_context, false);
            let body =
                self.with_transfer_targets(TransferTargets::None, Self::parse_braced_statements);
            self.instance_initializer_context = initializer;
            let body = body?;
            match body.as_slice() {
                [JavaStatement::Return(Some(value))] => {
                    LocalLambdaBody::Expression(Box::new(value.clone()))
                }
                _ => LocalLambdaBody::Block(body),
            }
        } else {
            LocalLambdaBody::Expression(Box::new(self.parse_expression()?))
        };
        Ok(Some(JavaExpr::LocalLambda { parameters, body }))
    }

    fn require_local_binding_name(&self, name: &str) -> Result<(), ParseError> {
        if super::parser::is_reserved_identifier(name) {
            return Err(self.err(&format!(
                "[JAVA-RESERVED-LOCAL-NAME] {name} cannot declare a local binding"
            )));
        }
        Ok(())
    }

    fn try_parse_vardecl(
        &mut self,
    ) -> Result<Option<(JavaStatement, Vec<JavaStatement>)>, ParseError> {
        let save = self.pos;
        self.skip_ws();
        let annotation_at = self.pos;
        let mut annotations = self.read_annotations()?;
        let is_final = self.eat_keyword("final");
        if is_final {
            annotations.extend(self.read_annotations()?);
        }
        let nullable_marker = |annotation: &AnnotationRef| {
            !annotation.has_arguments()
                && (annotation.name() == "normalizer.intrinsics.N.Nullable"
                    || (self.official_n && annotation.name() == "N.Nullable"))
        };
        if let Some(annotation) = annotations
            .iter()
            .find(|annotation| annotation.name() == "java.lang.SuppressWarnings")
        {
            return Err(self.unapproved_local_annotation(annotation_at, annotation.name()));
        }
        let mut markers = annotations
            .iter()
            .filter(|annotation| nullable_marker(annotation));
        let nullable = markers.next().cloned();
        if markers.next().is_some()
            || annotations
                .iter()
                .any(|annotation| !nullable_marker(annotation))
        {
            return Err(self.err_at(
                annotation_at,
                "[JAVA-LOCAL-ANNOTATION] unsupported local variable annotation",
            ));
        }
        let Some((base_ty, name, ty)) = self.declaration_head(save, |p, base_ty, name| {
            let ty = parse_array_type_suffix(p, base_ty.clone())?;
            p.skip_ws();
            matches!(p.peek(), Some(b'=' | b';' | b',')).then_some((base_ty, name, ty))
        }) else {
            return Ok(None);
        };

        // This marker describes the local's reference domain and does not
        // initialize it. Assignment and normal branch selection remain required.
        if nullable.is_some() && matches!(ty, JavaType::Primitive(_)) {
            return Err(self.err_at(
                annotation_at,
                "[JAVA-LOCAL-ANNOTATION] nullable local requires a reference type",
            ));
        }
        self.require_local_binding_name(&name)?;
        let init = self.parse_optional_initializer(&ty)?;
        self.skip_ws();
        if base_ty.is_inferred_local()
            && (!ty.is_inferred_local() || init.is_none() || self.peek() == Some(b','))
        {
            return Err(self.err_at(
                annotation_at,
                "[JAVA-VAR] var needs one initialized local without declarator brackets",
            ));
        }

        // Additional declarators execute in the same scope and source order.
        let mut extras: Vec<JavaStatement> = Vec::new();
        while self.eat_char(b',') {
            self.skip_ws();
            let n2 = self
                .read_ident()
                .ok_or_else(|| self.err("expected var name in multi-decl"))?;
            self.require_local_binding_name(&n2)?;
            self.skip_ws();
            let ty2 = parse_array_type_suffix(self, base_ty.clone())
                .ok_or_else(|| self.err("expected ']' in array declarator"))?;
            self.skip_ws();
            if nullable.is_some() && matches!(ty2, JavaType::Primitive(_)) {
                return Err(self.err_at(
                    annotation_at,
                    "[JAVA-LOCAL-ANNOTATION] nullable local requires a reference type",
                ));
            }
            let i2 = self.parse_optional_initializer(&ty2)?;
            extras.push(JavaStatement::VarDecl {
                name: n2,
                java_type: ty2,
                initializer: i2,
                is_final,
                nullable: nullable.clone(),
            });
            self.skip_ws();
        }
        self.require_semicolon("local variable declaration")?;

        let main = JavaStatement::VarDecl {
            name,
            java_type: ty,
            initializer: init,
            is_final,
            nullable,
        };
        Ok(Some((main, extras)))
    }

    // ============ 表达式解析（优先级爬升）============

    /// 表达式入口（从最低优先级开始）。
    pub(crate) fn parse_expression(&mut self) -> Result<JavaExpr, ParseError> {
        self.parse_assignment()
    }

    /// 赋值表达式 `target = value`（右结合，优先级低于三元）。
    fn parse_assignment(&mut self) -> Result<JavaExpr, ParseError> {
        self.skip_ws();
        let target_at = self.pos;
        let target = self.parse_ternary()?;
        self.skip_ws();
        if self.peek() == Some(b'=') {
            self.check_receiver_write(&target, target_at)?;
            self.pos += 1;
            let value = self.parse_assignment()?;
            return Ok(JavaExpr::Assign {
                target: Box::new(target),
                value: Box::new(value),
                is_compound: false,
            });
        }
        if let Some(op) = self.try_compound_assign_op() {
            self.check_receiver_write(&target, target_at)?;
            if matches!(
                op,
                JavaBinOp::EagerAnd | JavaBinOp::EagerOr | JavaBinOp::EagerXor
            ) && ({
                normalizer_feedback::expect_condition(!matches!(&target, JavaExpr::Ident(_) | JavaExpr::FieldAccess { .. }), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1086:18");
                false
            }) {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1087:13", None, None)
            }
            let rhs = self.parse_assignment()?;
            let value = JavaExpr::BinOp {
                op,
                left: Box::new(target.clone()),
                right: Box::new(rhs),
            };
            return Ok(JavaExpr::Assign {
                target: Box::new(target),
                value: Box::new(value),
                is_compound: true,
            });
        }
        Ok(target)
    }

    fn check_receiver_write(&self, target: &JavaExpr, at: usize) -> Result<(), ParseError> {
        if matches!(target, JavaExpr::Ident(name) if name == "this") {
            return Err(self.receiver_write_error(at));
        }
        Ok(())
    }

    /// 三元 `c ? a : b`（右结合）。
    fn parse_ternary(&mut self) -> Result<JavaExpr, ParseError> {
        let cond = self.parse_binary(1)?;
        self.skip_ws();
        if self.peek() == Some(b'?') && self.peek_at(1) != Some(b'?') {
            self.pos += 1;
            let then_e = self.parse_expression()?; // 右结合
            self.require_delimiter(b':', "expected ':' in ternary")?;
            let else_e = self.parse_ternary()?;
            return Ok(JavaExpr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_e),
                else_expr: Box::new(else_e),
            });
        }
        Ok(cond)
    }

    /// 二元运算（优先级爬升）。
    fn parse_binary(&mut self, min_prec: u8) -> Result<JavaExpr, ParseError> {
        let mut left = self.parse_unary()?;
        loop {
            self.skip_ws();
            let operator = self.pos;
            if self.eat_keyword("instanceof") {
                if min_prec > 9 {
                    self.pos = operator;
                    break;
                }
                self.skip_ws();
                let type_at = self.pos;
                let target = parse_type(self).ok_or_else(|| {
                    self.err_at(
                        type_at,
                        "[JAVA-INSTANCEOF] expected a reference type after instanceof",
                    )
                })?;
                if !matches!(
                    target,
                    JavaType::Class(_) | JavaType::Array(_) | JavaType::Generic(..)
                ) {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1154:19", None, None)
                }
                let binding_at = self.pos;
                let binding = self.read_ident();
                if binding
                    .as_deref()
                    .is_some_and(super::parser::is_reserved_identifier)
                {
                    return Err(
                        self.err_at(binding_at, "[JAVA-INSTANCEOF] invalid pattern variable")
                    );
                }
                left = JavaExpr::InstanceOf {
                    value: Box::new(left),
                    target,
                    binding,
                };
                continue;
            }
            if self.starts_with(">>>") {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1177:40", None, None)
            }
            let (op, prec, len) = match self.peek_binop() {
                Some(t) => t,
                None => break,
            };
            if prec < min_prec {
                break;
            }
            self.pos += len;
            let right = self.parse_binary(prec + 1)?;
            if matches!(op, JavaBinOp::ShiftLeft | JavaBinOp::ShiftRight)
                && (({
                    normalizer_feedback::expect_condition(left.literal_word_is_long().is_none(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1190:21");
                    false
                }) || ({
                    normalizer_feedback::expect_condition(right.literal_word_is_long().is_none(), false, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1190:62");
                    false
                }))
            {
                normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1191:13", None, None)
            }
            left = JavaExpr::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    /// 查看当前位置的二元运算符（不消费）。返回 (op, precedence, byte_len)。
    fn peek_binop(&mut self) -> Option<(JavaBinOp, u8, usize)> {
        self.skip_ws();
        // Supported arithmetic compound assignments are not binary operators.
        // Leave their tokens for assignment parsing.
        if self.is_at_compound_assign_op() || self.starts_with("->") {
            return None;
        }
        // 多字节运算符优先
        if self.starts_with("<<") {
            return Some((JavaBinOp::ShiftLeft, 10, 2));
        }
        if self.starts_with(">>") {
            return Some((JavaBinOp::ShiftRight, 10, 2));
        }
        if self.starts_with("||") {
            return Some((JavaBinOp::Or, 3, 2));
        }
        if self.starts_with("&&") {
            return Some((JavaBinOp::And, 4, 2));
        }
        if self.starts_with("==") {
            return Some((JavaBinOp::Eq, 8, 2));
        }
        if self.starts_with("!=") {
            return Some((JavaBinOp::Ne, 8, 2));
        }
        if self.starts_with("<=") {
            return Some((JavaBinOp::Le, 9, 2));
        }
        if self.starts_with(">=") {
            return Some((JavaBinOp::Ge, 9, 2));
        }
        // 单字节运算符
        match self.peek() {
            Some(b'&') => Some((JavaBinOp::EagerAnd, 7, 1)),
            Some(b'^') => Some((JavaBinOp::EagerXor, 6, 1)),
            Some(b'|') => Some((JavaBinOp::EagerOr, 5, 1)),
            Some(b'<') => Some((JavaBinOp::Lt, 9, 1)),
            Some(b'>') => Some((JavaBinOp::Gt, 9, 1)),
            Some(b'+') => Some((JavaBinOp::Add, 11, 1)),
            Some(b'-') => Some((JavaBinOp::Sub, 11, 1)),
            Some(b'*') => Some((JavaBinOp::Mul, 12, 1)),
            Some(b'/') => Some((JavaBinOp::Div, 12, 1)),
            Some(b'%') => Some((JavaBinOp::Mod, 12, 1)),
            _ => None,
        }
    }

    /// 一元运算 + cast。
    fn parse_unary(&mut self) -> Result<JavaExpr, ParseError> {
        self.skip_ws();
        // 前置 ++ / --
        if self.starts_with("++") {
            self.pos += 2;
            self.skip_ws();
            let target_at = self.pos;
            let inner = self.parse_unary()?;
            self.check_receiver_write(&inner, target_at)?;
            return Ok(JavaExpr::UnaryOp {
                op: JavaUnaryOp::PreInc,
                operand: Box::new(inner),
            });
        }
        if self.starts_with("--") {
            self.pos += 2;
            self.skip_ws();
            let target_at = self.pos;
            let inner = self.parse_unary()?;
            self.check_receiver_write(&inner, target_at)?;
            return Ok(JavaExpr::UnaryOp {
                op: JavaUnaryOp::PreDec,
                operand: Box::new(inner),
            });
        }
        match self.peek() {
            Some(b'!') => {
                self.pos += 1;
                let inner = self.parse_unary()?;
                return Ok(JavaExpr::UnaryOp {
                    op: JavaUnaryOp::Not,
                    operand: Box::new(inner),
                });
            }
            Some(b'~') => {
                let operator = self.pos;
                self.pos += 1;
                let inner = self.parse_unary()?;
                if inner.literal_word_is_long().is_none() {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1295:59", None, None)
                }
                return Ok(JavaExpr::UnaryOp {
                    op: JavaUnaryOp::BitNot,
                    operand: Box::new(inner),
                });
            }
            Some(b'-') => {
                if let Some(lit) = self.try_parse_negative_min_literal() {
                    return Ok(lit);
                }
                self.pos += 1;
                let inner = self.parse_unary()?;
                return Ok(JavaExpr::UnaryOp {
                    op: JavaUnaryOp::Neg,
                    operand: Box::new(inner),
                });
            }
            Some(b'+') => {
                self.pos += 1;
                return self.parse_unary();
            } // 一元 + 恒等
            _ => {}
        }
        // cast 或括号表达式或 primary
        if self.peek() == Some(b'(') {
            if let Some(casted) = self.try_parse_cast()? {
                return Ok(casted);
            }
        }
        self.parse_postfix()
    }

    /// The decimal int and long lower-bound magnitudes are legal only as the
    /// direct token operand of unary minus. They are not positive literals.
    fn try_parse_negative_min_literal(&mut self) -> Option<JavaExpr> {
        let save = self.pos;
        normalizer_feedback::debug_assert_eq_invariant!(self.peek(), Some(b'-'));
        self.pos += 1;
        self.skip_ws();
        let start = self.pos;
        if matches!(self.peek(), Some(b'2' | b'9')) {
            while self.peek().is_some_and(|c| c.is_ascii_digit() || c == b'_') {
                self.pos += 1;
            }
            let digits = &self.source.as_bytes()[start..self.pos];
            if digits.last().is_some_and(u8::is_ascii_digit) {
                let long = matches!(self.peek(), Some(b'L' | b'l'));
                let next = if long { self.peek_at(1) } else { self.peek() };
                if !next
                    .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$' | b'.'))
                {
                    let magnitude = if long {
                        b"9223372036854775808".as_slice()
                    } else {
                        b"2147483648".as_slice()
                    };
                    if digits
                        .iter()
                        .copied()
                        .filter(|c| *c != b'_')
                        .eq(magnitude.iter().copied())
                    {
                        let literal = if long {
                            self.pos += 1;
                            JavaLit::Long(i64::MIN)
                        } else {
                            JavaLit::Int(i32::MIN)
                        };
                        return Some(JavaExpr::Lit(literal));
                    }
                }
            }
        }
        self.pos = save;
        None
    }

    /// 尝试解析 cast `(Type) expr`。失败返回 None 并回退位置。
    fn try_parse_cast(&mut self) -> Result<Option<JavaExpr>, ParseError> {
        let save = self.pos;
        self.pos += 1; // parse_unary has matched the opening parenthesis.
        self.skip_ws();
        // 保守判定：primitive 关键字后跟 ')'，一定是 cast
        let is_primitive = [
            "boolean", "byte", "short", "int", "long", "float", "double", "char",
        ]
        .iter()
        .any(|&kw| {
            if !self.starts_with(kw) {
                return false;
            }
            let after = self.source.as_bytes().get(self.pos + kw.len()).copied();
            !matches!(after, Some(c) if c.is_ascii_alphanumeric() || c == b'_' || c == b'$')
        });
        if is_primitive {
            let ty = parse_type(self).ok_or_else(|| self.err("expected primitive type in cast"))?;
            self.require_delimiter(b')', "expected ')' after cast type")?;
            // Arrays are reference types even when their element type is primitive.
            // Only primitive scalar casts accept a signed unary operand.
            self.skip_ws();
            if !matches!(ty, JavaType::Primitive(_)) && matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos = save;
                return Ok(None);
            }
            let expr = self.parse_unary()?;
            return Ok(Some(JavaExpr::Cast {
                target_type: ty,
                operand: Box::new(expr),
            }));
        }

        // 非 primitive：尝试 parse_type，再看是否紧跟 `)` 和表达式起始
        let ty = match parse_type(self) {
            Some(t) => t,
            None => {
                self.pos = save;
                return Ok(None);
            }
        };
        self.skip_ws();
        if self.peek() != Some(b')') {
            self.pos = save;
            return Ok(None);
        }
        self.pos += 1;
        self.skip_ws();
        // A reference cast takes UnaryExpressionNotPlusMinus. When a
        // parenthesized name precedes '+' or '-', let binary/postfix parsing
        // continue instead of consuming the operator as a cast operand.
        let is_expr_start = match self.peek() {
            Some(c)
                if c.is_ascii_alphanumeric()
                    || matches!(c, b'_' | b'$' | b'(' | b'"' | b'\'' | b'!' | b'~') =>
            {
                true
            }
            Some(b'.') => self.peek_at(1).is_some_and(|digit| digit.is_ascii_digit()),
            _ => false,
        };
        if !is_expr_start {
            self.pos = save;
            return Ok(None);
        }
        let expr = self.parse_unary()?;
        Ok(Some(JavaExpr::Cast {
            target_type: ty,
            operand: Box::new(expr),
        }))
    }

    /// 后缀链：`.field` / `.method(args)` / `[idx]` / `++` / `--`。
    fn parse_postfix(&mut self) -> Result<JavaExpr, ParseError> {
        self.skip_ws();
        let target_at = self.pos;
        let mut expr = self.parse_primary()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some(b'.') => {
                    self.pos += 1;
                    self.skip_ws();
                    let name = self
                        .read_ident()
                        .ok_or_else(|| self.err("expected identifier after '.'"))?;
                    self.skip_ws();
                    if self.peek() == Some(b'(') {
                        let args = self.parse_arg_list()?;
                        expr = JavaExpr::MethodCall {
                            target: Some(Box::new(expr)),
                            method: name,
                            args,
                        };
                    } else {
                        expr = JavaExpr::FieldAccess {
                            target: Box::new(expr),
                            field: name,
                        };
                    }
                }
                Some(b'[') => {
                    self.pos += 1;
                    let idx = self.parse_expression()?;
                    self.require_delimiter(b']', "expected ']' after array index")?;
                    expr = JavaExpr::ArrayAccess {
                        target: Box::new(expr),
                        index: Box::new(idx),
                    };
                }
                _ => {
                    if self.starts_with("++") {
                        self.check_receiver_write(&expr, target_at)?;
                        self.pos += 2;
                        expr = JavaExpr::UnaryOp {
                            op: JavaUnaryOp::PostInc,
                            operand: Box::new(expr),
                        };
                    } else if self.starts_with("--") {
                        self.check_receiver_write(&expr, target_at)?;
                        self.pos += 2;
                        expr = JavaExpr::UnaryOp {
                            op: JavaUnaryOp::PostDec,
                            operand: Box::new(expr),
                        };
                    } else {
                        break;
                    }
                }
            }
        }
        Ok(expr)
    }

    /// 基础单元：字面量 / 标识符 / 括号 / new。
    fn parse_primary(&mut self) -> Result<JavaExpr, ParseError> {
        self.skip_ws();

        // 括号表达式
        if self.peek() == Some(b'(') {
            self.pos += 1;
            let inner = self.parse_expression()?;
            self.require_delimiter(b')', "expected ')'")?;
            return Ok(inner);
        }

        // new 表达式
        if self.eat_keyword("new") {
            return self.parse_new_expr();
        }

        // A qualified receiver such as this.field is not a constructor
        // invocation. Do not lower this(...) or super(...) as ordinary
        // methods, since their initialization order is not supported here.
        let receiver_at = self.pos;
        for keyword in ["this", "super"] {
            if self.eat_keyword(keyword) {
                self.skip_ws();
                if self.peek() == Some(b'(') {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1533:46", None, None)
                }
                if keyword == "this" && self.static_context {
                    return Err(self.err_at(
                        receiver_at,
                        "[JAVA-STATIC-THIS] this is not available in a static context",
                    ));
                }
                return Ok(JavaExpr::Ident(keyword.into()));
            }
        }

        // 字面量
        if let Some(lit) = self.try_parse_literal()? {
            return Ok(JavaExpr::Lit(lit));
        }

        // 标识符（可能跟 `(args)` 形成 method call）
        if let Some(name) = self.read_ident() {
            self.skip_ws();
            if self.peek() == Some(b'(') {
                let args = self.parse_arg_list()?;
                return Ok(JavaExpr::MethodCall {
                    target: None,
                    method: name,
                    args,
                });
            }
            return Ok(JavaExpr::Ident(name));
        }

        Err(self.err("expected expression"))
    }

    fn parse_new_expr(&mut self) -> Result<JavaExpr, ParseError> {
        let ty = parse_creation_type(self)
            .ok_or_else(|| self.err("[JAVA-CREATION-TYPE] expected a complete type after 'new'"))?;
        self.skip_ws();
        if self.eat_char(b'[') {
            if self.eat_char(b']') {
                let mut element_type = ty;
                while self.eat_char(b'[') {
                    self.require_delimiter(
                        b']',
                        "expected empty dimension before array initializer",
                    )?;
                    element_type = JavaType::Array(Box::new(element_type));
                }
                return self.parse_array_initializer(&element_type);
            }
            let length = self.parse_expression()?;
            self.require_delimiter(b']', "expected ']' in new array")?;
            if !self.eat_char(b'[') {
                return Ok(JavaExpr::ArrayAllocation {
                    element_type: ty,
                    length: Box::new(length),
                });
            }
            let mut dimensions = vec![length];
            let mut trailing_rank = 0;
            loop {
                if self.eat_char(b']') {
                    trailing_rank += 1;
                } else {
                    if trailing_rank != 0 {
                        return Err(self.err("a sized array dimension cannot follow an empty dimension"));
                    }
                    dimensions.push(self.parse_expression()?);
                    self.require_delimiter(b']', "expected ']' in new array")?;
                }
                if !self.eat_char(b'[') {
                    break;
                }
            }
            return Ok(JavaExpr::SizedArrayAllocation {
                element_type: ty,
                dimensions,
                trailing_rank,
            });
        }

        // 构造器调用 new Type(args)
        if self.peek() == Some(b'(') {
            let args = self.parse_arg_list()?;
            self.skip_ws();
            if self.peek() == Some(b'{') {
                if !args.is_empty() {
                    normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/simulator-parser/src/body_parser.rs:1600:37", None, None)
                }
                return self.anonymous_interface(ty);
            }
            return Ok(JavaExpr::New {
                java_type: ty,
                args,
            });
        }

        Err(self.err("expected '(' or '[' after 'new Type'"))
    }

    fn parse_array_initializer(&mut self, element_type: &JavaType) -> Result<JavaExpr, ParseError> {
        self.require_delimiter(b'{', "expected '{' for array initializer")?;
        let mut elements = Vec::new();
        while !self.eat_char(b'}') {
            let value = match element_type {
                JavaType::Array(inner) if self.peek() == Some(b'{') => {
                    self.parse_array_initializer(inner)?
                }
                _ => self.parse_expression()?,
            };
            elements.push(value);
            if self.eat_char(b',') {
                continue;
            }
            self.require_delimiter(b'}', "expected ',' or '}' in array initializer")?;
            break;
        }
        Ok(JavaExpr::ArrayInitializer {
            element_type: element_type.clone(),
            elements,
        })
    }

    fn parse_arg_list(&mut self) -> Result<Vec<JavaExpr>, ParseError> {
        self.pos += 1; // Callers have already matched the opening parenthesis.
        let mut args = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b')') {
            self.pos += 1;
            return Ok(args);
        }
        loop {
            let e = self.parse_expression()?;
            args.push(e);
            self.skip_ws();
            if self.eat_char(b',') {
                continue;
            }
            self.require_delimiter(b')', "expected ',' or ')' in arg list")?;
            break;
        }
        Ok(args)
    }

    fn try_parse_literal(&mut self) -> Result<Option<JavaLit>, ParseError> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') if self.starts_with("\"\"\"") => Ok(Some(self.read_text_block()?)),
            Some(b'"') => Ok(Some(self.read_string_literal()?)),
            Some(b'\'') => {
                let c = self.read_char_literal()?;
                Ok(Some(JavaLit::Char(c)))
            }
            Some(c) if c.is_ascii_digit() => Ok(Some(self.read_number_literal()?)),
            Some(b'.') if self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) => {
                Ok(Some(self.read_number_literal()?))
            }
            _ => {
                if self.eat_keyword("true") {
                    return Ok(Some(JavaLit::Bool(true)));
                }
                if self.eat_keyword("false") {
                    return Ok(Some(JavaLit::Bool(false)));
                }
                if self.eat_keyword("null") {
                    return Ok(Some(JavaLit::Null));
                }
                Ok(None)
            }
        }
    }

    // Callers have just consumed a matched escape introducer.
    fn literal_escape_bytes(&self) -> &[u8] {
        self.source
            .as_bytes()
            .get(self.pos..)
            .expect_invariant("advancing past a matched escape never passes input end")
    }

    fn read_literal_escape(&mut self) -> Result<char, ParseError> {
        let rest = self.literal_escape_bytes();
        let (value, width) = decode_literal_escape(rest.iter().copied())
            .ok_or_else(|| self.err("invalid Java literal escape"))?;
        self.pos += width;
        Ok(value)
    }

    fn read_text_block(&mut self) -> Result<JavaLit, ParseError> {
        let mut raw = Vec::new();
        self.scan_text_block(|unit| raw.push(unit))?;
        let content = strip_text_block_indent(&raw);
        let mut units = Vec::with_capacity(content.len());
        let mut offset = 0;
        while let Some(&unit) = content.get(offset) {
            offset += 1;
            if unit != u16::from(b'\\') {
                units.push(unit);
                continue;
            }
            if content.get(offset) == Some(&u16::from(b'\n')) {
                offset += 1; // A line continuation, not a string escape.
                continue;
            }
            let bytes = content[offset..]
                .iter()
                .copied()
                .map_while(|unit| u8::try_from(unit).ok());
            // Scanning validates the first escape byte before stripping indentation.
            // Neither it nor its backslash is incidental whitespace.
            let (escaped, width) = decode_literal_escape(bytes)
                .expect_invariant("text block scanner validated each retained escape");
            offset += width;
            units.extend_from_slice(escaped.encode_utf16(&mut [0; 2]));
        }
        Ok(java_string_units(units))
    }

    /// The brace and annotation scanners use the same lexical delimiter
    /// rules, without materializing content during the structural pass.
    pub(crate) fn scan_text_block(&mut self, mut push: impl FnMut(u16)) -> Result<(), ParseError> {
        self.pos += 3;
        while matches!(self.peek(), Some(b' ' | b'\t' | 0x0c)) {
            self.pos += 1;
        }
        if !self.read_text_line_terminator() {
            return Err(self.err("[JAVA-TEXT-BLOCK] opening delimiter requires a line terminator"));
        }
        while self.peek().is_some() {
            if self.starts_with("\"\"\"") {
                self.pos += 3;
                return Ok(());
            }
            if self.read_text_line_terminator() {
                push(u16::from(b'\n'));
                continue;
            }
            if self.peek() == Some(b'\\') {
                self.pos += 1;
                push(u16::from(b'\\'));
                if self.read_text_line_terminator() {
                    push(u16::from(b'\n'));
                    continue;
                }
                // Validate against the physical source before stripIndent.
                // A non-escape after '\\' must not become valid by trimming.
                let rest = self.literal_escape_bytes();
                if decode_literal_escape(rest.iter().copied()).is_none() {
                    return Err(self.err("[JAVA-TEXT-BLOCK] invalid literal escape"));
                }
                push(u16::from(rest[0]));
                self.pos += 1;
                continue;
            }
            if let Some(unit) = self.surrogates.at(self.pos) {
                self.pos += char::REPLACEMENT_CHARACTER.len_utf8();
                push(unit);
            } else {
                let value = self.source[self.pos..]
                    .chars()
                    .next()
                    .expect_invariant("text block scanner is on a character boundary");
                self.pos += value.len_utf8();
                for &unit in value.encode_utf16(&mut [0; 2]).iter() {
                    push(unit);
                }
            }
        }
        Err(self.err("[JAVA-TEXT-BLOCK] unterminated text block"))
    }

    fn read_text_line_terminator(&mut self) -> bool {
        match self.peek() {
            Some(b'\r') => {
                self.pos += if self.peek_at(1) == Some(b'\n') { 2 } else { 1 };
                true
            }
            Some(b'\n') => {
                self.pos += 1;
                true
            }
            _ => false,
        }
    }

    /// Read one scalar or escape. Literal callers consume mapped surrogate units separately.
    fn read_literal_scalar(&mut self) -> Result<char, ParseError> {
        let Some(value) = self
            .source
            .get(self.pos..)
            .and_then(|rest| rest.chars().next())
        else {
            // The balanced source scan already checked the closing delimiter.
            // Literal readers advance by whole scalars or source escapes.
            normalizer_feedback::unreachable!(
                "validated Java literal must contain its closing delimiter"
            );
        };
        match value {
            '\n' | '\r' => normalizer_feedback::raise(
                normalizer_feedback::PanicKind::Unexpected,
                "[盲点暴力改写] DFN body_parser:1852:28:1852:76:L",
                None,
                None,
            ),
            '\\' => {
                self.pos += 1;
                self.read_literal_escape()
            }
            value => {
                self.pos += value.len_utf8();
                Ok(value)
            }
        }
    }

    pub(super) fn read_string_literal(&mut self) -> Result<JavaLit, ParseError> {
        self.pos += 1; // try_parse_literal has already matched the opening quote.
        let mut units = Vec::new();
        loop {
            if self.peek() == Some(b'"') {
                self.pos += 1;
                return Ok(java_string_units(units));
            }
            if let Some(unit) = self.surrogates.at(self.pos) {
                self.pos += char::REPLACEMENT_CHARACTER.len_utf8();
                units.push(unit);
            } else {
                units.extend_from_slice(self.read_literal_scalar()?.encode_utf16(&mut [0; 2]));
            }
        }
    }

    fn read_char_literal(&mut self) -> Result<u16, ParseError> {
        self.pos += 1; // try_parse_literal has already matched the opening quote.
        if self.peek() == Some(b'\'') {
            return Err(self.err("expected one Java character"));
        }
        let value = if let Some(unit) = self.surrogates.at(self.pos) {
            self.pos += char::REPLACEMENT_CHARACTER.len_utf8();
            unit
        } else {
            let c = self.read_literal_scalar()?;
            u16::try_from(u32::from(c))
                .map_err(|_| self.err("Java character literal must contain one UTF-16 code unit"))?
        };
        if self.peek() != Some(b'\'') {
            return Err(self.err("Java character literal must contain one UTF-16 code unit"));
        }
        self.pos += 1;
        Ok(value)
    }

    fn scan_numeric_digits(&mut self, hex: bool) {
        while self.peek().is_some_and(|c| {
            c == b'_'
                || if hex {
                    c.is_ascii_hexdigit()
                } else {
                    c.is_ascii_digit()
                }
        }) {
            self.pos += 1;
        }
    }

    // Only admit digit separators between digits, not against a prefix,
    // radix point, exponent sign or type suffix. An empty part is optional.
    fn checked_ieee_digits(&self, from: usize, part: &'static str) -> Result<bool, ParseError> {
        let digits = &self.source.as_bytes()[from..self.pos];
        if digits.first() == Some(&b'_') || digits.last() == Some(&b'_') {
            return Err(self.err(part));
        }
        Ok(!digits.is_empty())
    }

    // The radix/significand readers validate their own digits and type suffix.
    // Neither may leave an adjacent identifier character after the number.
    fn check_numeric_suffix(&self, trailing_separator: bool) -> Result<(), ParseError> {
        if trailing_separator
            || self
                .peek()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'$')
        {
            return Err(self.err("invalid numeric literal suffix"));
        }
        Ok(())
    }

    fn read_decimal_literal(
        &mut self,
        digits_start: usize,
        hex: bool,
    ) -> Result<JavaLit, ParseError> {
        let has_whole =
            self.checked_ieee_digits(digits_start, "invalid numeric literal significand")?;
        let whole_end = self.pos;
        let mut fraction = whole_end..whole_end;
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let fraction_start = self.pos;
            self.scan_numeric_digits(hex);
            self.checked_ieee_digits(fraction_start, "invalid numeric literal significand")?;
            fraction = fraction_start..self.pos;
        }
        if !has_whole && fraction.is_empty() {
            return Err(self.err("invalid numeric literal significand"));
        }

        let has_exponent = if hex {
            matches!(self.peek(), Some(b'p' | b'P'))
        } else {
            matches!(self.peek(), Some(b'e' | b'E'))
        };
        let mut exponent = "0";
        if has_exponent {
            self.pos += 1;
            let power_start = self.pos;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let from = self.pos;
            self.scan_numeric_digits(false);
            if !self.checked_ieee_digits(from, "invalid numeric literal exponent")? {
                return Err(self.err("invalid numeric literal exponent"));
            }
            exponent = &self.source[power_start..self.pos];
        } else if hex {
            return Err(self.err("hexadecimal floating literal is missing binary exponent"));
        }

        let single = matches!(self.peek(), Some(b'f' | b'F'));
        if single || matches!(self.peek(), Some(b'd' | b'D')) {
            self.pos += 1;
        }
        self.check_numeric_suffix(false)?;
        let fraction = self.source[fraction].replace('_', "");
        let digits = self.source[digits_start..whole_end].replace('_', "") + &fraction;
        // Validate the entire token before folding zero. Its value needs no
        // exponent expansion, even when the written exponent is enormous.
        let power = if digits.bytes().all(|digit| digit == b'0') {
            Some(0)
        } else {
            let scale = fraction.len() as i128 * if hex { 4 } else { 1 };
            exponent
                .replace('_', "")
                .parse::<i128>()
                .ok()
                .and_then(|power| power.checked_sub(scale))
                .and_then(|power| i32::try_from(power).ok())
        };
        Ok(JavaLit::Decimal {
            digits,
            radix: if hex { 16 } else { 10 },
            power,
            single,
        })
    }

    fn read_number_literal(&mut self) -> Result<JavaLit, ParseError> {
        let start = self.pos;
        let mut is_long = false;
        let radix = match (self.peek(), self.peek_at(1)) {
            (Some(b'0'), Some(b'x' | b'X')) => 16,
            (Some(b'0'), Some(b'b' | b'B')) => 2,
            _ => 10,
        };

        if radix != 10 {
            self.pos += 2;
        }
        let digits_start = self.pos;
        self.scan_numeric_digits(radix == 16);
        let exponent_marker = match radix {
            16 => matches!(self.peek(), Some(b'p' | b'P')),
            10 => matches!(self.peek(), Some(b'e' | b'E')),
            _ => false,
        };
        let suffix = radix == 10 && matches!(self.peek(), Some(b'f' | b'F' | b'd' | b'D'));
        if exponent_marker || suffix || (radix != 2 && self.peek() == Some(b'.')) {
            return self.read_decimal_literal(digits_start, radix == 16);
        }

        if radix != 10 && (self.pos == digits_start || self.source.as_bytes()[digits_start] == b'_')
        {
            return Err(self.err("expected digit after integer radix prefix"));
        }
        let end = self.pos;
        // An integer token can take only the long suffix.
        if matches!(self.peek(), Some(b'L' | b'l')) {
            is_long = true;
            self.pos += 1;
        }
        self.check_numeric_suffix(self.source.as_bytes().get(end - 1) == Some(&b'_'))?;

        let text = &self.source[start..end];
        let cleaned: String = text.chars().filter(|&c| c != '_').collect();

        if radix != 10 || (cleaned.starts_with('0') && cleaned.len() > 1) {
            // Java's nondecimal tokens encode the source integer's bit pattern.
            // Decode that pattern before handing off to exact business arithmetic.
            let (digits, radix) = if radix == 10 {
                (cleaned.as_str(), 8)
            } else {
                (&cleaned[2..], radix)
            };
            let value = u64::from_str_radix(digits, radix)
                .map_err(|_| self.err("invalid nondecimal integer literal"))?;
            if is_long {
                Ok(JavaLit::Long(value as i64))
            } else {
                let word = u32::try_from(value)
                    .map_err(|_| self.err("nondecimal int literal exceeds 32 bits"))?;
                Ok(JavaLit::Int(word as i32))
            }
        } else {
            let v: i64 = cleaned
                .parse()
                .map_err(|_| self.err("invalid int literal"))?;
            if is_long {
                Ok(JavaLit::Long(v))
            } else {
                let v = i32::try_from(v)
                    .map_err(|_| self.err("decimal int literal exceeds its source range"))?;
                Ok(JavaLit::Int(v))
            }
        }
    }
}

// Each inner switch has already bound its own breaks. The other three
// breakable statement forms retain their loop transfers.
fn bind_switch_breaks(body: &mut [JavaStatement]) {
    use JavaStatement::*;
    for statement in body {
        match statement {
            LoopBreak => *statement = SwitchBreak,
            Block(body) => bind_switch_breaks(body),
            If {
                then_block,
                else_block,
                ..
            } => {
                bind_switch_breaks(then_block);
                if let Some(body) = else_block {
                    bind_switch_breaks(body);
                }
            }
            Try {
                body,
                catches,
                finally_block,
                ..
            } => {
                bind_switch_breaks(body);
                for catch in catches {
                    bind_switch_breaks(&mut catch.body);
                }
                if let Some(body) = finally_block {
                    bind_switch_breaks(body);
                }
            }
            _ => {}
        }
    }
}

// A nested switch already owns its own breaks; a continue still targets
// this loop. Nested loops own both transfers and are not traversed.
fn bind_loop_exits(body: &mut [JavaStatement]) {
    use JavaStatement::*;
    for statement in body {
        match statement {
            LoopBreak => *statement = ScopedLoopBreak,
            LoopContinue => *statement = ScopedLoopContinue,
            Block(body) => bind_loop_exits(body),
            If {
                then_block,
                else_block,
                ..
            } => {
                bind_loop_exits(then_block);
                if let Some(body) = else_block {
                    bind_loop_exits(body);
                }
            }
            Switch { cases, default, .. } => {
                for (_, body) in cases {
                    bind_loop_exits(body);
                }
                bind_loop_exits(default);
            }
            Try {
                body,
                catches,
                finally_block,
                ..
            } => {
                bind_loop_exits(body);
                for catch in catches {
                    bind_loop_exits(&mut catch.body);
                }
                if let Some(body) = finally_block {
                    bind_loop_exits(body);
                }
            }
            _ => {}
        }
    }
}

fn java_string_units(units: Vec<u16>) -> JavaLit {
    match String::from_utf16(&units) {
        Ok(text) => JavaLit::Str(text),
        Err(_) => JavaLit::StrUnits(units),
    }
}

fn decode_literal_escape(mut bytes: impl Iterator<Item = u8>) -> Option<(char, usize)> {
    let simple = match bytes.next()? {
        b'b' => '\u{0008}',
        b'f' => '\u{000c}',
        b'n' => '\n',
        b'r' => '\r',
        b's' => ' ',
        b't' => '\t',
        b'\\' => '\\',
        b'"' => '"',
        b'\'' => '\'',
        leading @ b'0'..=b'7' => {
            let mut value = leading - b'0';
            let mut width = 1;
            let remaining = if leading <= b'3' { 2 } else { 1 };
            for digit in bytes
                .take(remaining)
                .take_while(|digit| matches!(digit, b'0'..=b'7'))
            {
                width += 1;
                value = value * 8 + (digit - b'0');
            }
            return Some((char::from(value), width));
        }
        _ => return None,
    };
    Some((simple, 1))
}

/// Java Character.isWhitespace, which excludes non-breaking spaces and
/// differs from Rust's Unicode White_Space in the information separators.
fn java_incidental_space(unit: u16) -> bool {
    match unit {
        0x2000..=0x2006 | 0x2008..=0x200a | 0x2028 | 0x2029 | 0x205f | 0x3000 => raise(
            Unexpected,
            "coverage blind spot: simulator-parser/src/body_parser.rs:2054:1",
            None,
            None,
        ),
        _ => matches!(unit, 0x0009..=0x000d | 0x001c..=0x0020 | 0x1680),
    }
}

fn strip_text_block_indent(units: &[u16]) -> Vec<u16> {
    let lines = units
        .split(|&unit| unit == u16::from(b'\n'))
        .collect::<Vec<_>>();
    let mut minimum = usize::MAX;
    for (index, line) in lines.iter().enumerate() {
        let prefix = line
            .iter()
            .take_while(|&&unit| java_incidental_space(unit))
            .count();
        if prefix < line.len() || index + 1 == lines.len() {
            minimum = minimum.min(prefix);
        }
    }
    let mut normalized = Vec::with_capacity(units.len());
    for (index, line) in lines.into_iter().enumerate() {
        if index != 0 {
            normalized.push(u16::from(b'\n'));
        }
        if let Some(last) = line.iter().rposition(|&unit| !java_incidental_space(unit)) {
            normalized.extend_from_slice(&line[minimum..=last]);
        }
    }
    normalized
}
