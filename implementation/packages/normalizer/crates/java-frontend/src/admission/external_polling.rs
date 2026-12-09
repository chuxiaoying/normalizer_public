//! Source admission for waits whose only exit depends on an external response.
use super::{entry_binding::ResolvedInstanceEntry, source_ports::SourcePort};
use simulator_parser::{
    JavaBinOp, JavaClass, JavaExpr, JavaLit, JavaStatement, JavaType, JavaUnaryOp,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn validate_entry(
    entry: ResolvedInstanceEntry<'_>,
    locator: &str,
    ports: &BTreeMap<String, SourcePort>,
) -> Result<(), String> {
    let ResolvedInstanceEntry { owner, method } = entry;
    let owner_name = owner.full_name();
    let mut shadowed: BTreeSet<&str> = method
        .params()
        .iter()
        .map(|(_, name)| name.as_str())
        .collect();

    for statement in method.body().unwrap_or_default() {
        match statement {
            JavaStatement::VarDecl { name, .. } => {
                shadowed.insert(name.as_str());
            }
            JavaStatement::Return(_) | JavaStatement::Throw(_) => break,
            JavaStatement::While { .. } | JavaStatement::For { .. } => {
                let (cond, body) = match statement {
                    JavaStatement::While { cond, body } => (cond, body),
                    JavaStatement::For {
                        init: None,
                        cond: Some(cond),
                        update,
                        body,
                        ..
                    } if update.is_empty() => (cond, body),
                    _ => continue,
                };
                let boundary = |expr: &JavaExpr| external_call(&owner_name, ports, &shadowed, expr);
                if let Some(probe) = poll_operand(cond, &boundary).filter(|_| {
                    body.iter().all(|statement| {
                        matches!(statement, JavaStatement::ExprStmt(expr)
                        if boundary(expr).is_some() || ({ normalizer_feedback::expect_condition(inert_local_call(owner, expr), true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:38:56"); true }))
                    })
                }) {
                    return Err(crate::preprocess::required(
                        "NORM-EXTERNAL-POLL",
                        locator,
                        &format!("termination depends on external response from {probe}; no finite bound is declared"),
                        "Supply an explicit completion contract or a bounded polling policy.",
                    ));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

// Negation and comparison to a literal change which response exits
// the loop, but cannot establish when such a response will first occur.
fn poll_operand<'a>(
    expr: &JavaExpr,
    boundary: &impl Fn(&JavaExpr) -> Option<(&'a SourcePort, String)>,
) -> Option<String> {
    match expr {
        JavaExpr::UnaryOp {
            op: JavaUnaryOp::Not,
            operand,
        } => poll_operand(operand, boundary),
        JavaExpr::BinOp {
            op: JavaBinOp::Eq | JavaBinOp::Ne,
            left,
            right,
        } => match (left.as_ref(), right.as_ref()) {
            (operand, JavaExpr::Lit(JavaLit::Bool(_)))
            | (JavaExpr::Lit(JavaLit::Bool(_)), operand) => poll_operand(operand, boundary),
            (operand, JavaExpr::Lit(JavaLit::Int(_) | JavaLit::Long(_)))
            | (JavaExpr::Lit(JavaLit::Int(_) | JavaLit::Long(_)), operand) => {
                let (port, probe) = boundary(operand)?;
                super::integral(&port.returns).then_some(probe)
            }
            _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:78:18", None, None),
        },
        _ => {
            let (port, probe) = boundary(expr)?;
            matches!(&port.returns, JavaType::Primitive(name) if ({ normalizer_feedback::expect_condition(name == "boolean", true, "coverage blind spot: d299060b0:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:82:66"); true })).then_some(probe)
        }
    }
}

fn plain_argument(expr: &JavaExpr) -> bool {
    match expr {
        JavaExpr::Ident(_) | JavaExpr::Lit(_) => true,
        JavaExpr::BinOp {
            op: JavaBinOp::Add | JavaBinOp::Sub | JavaBinOp::Mul,
            left,
            right,
        } => ({ normalizer_feedback::expect_condition(plain_argument(left), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:94:14"); true }) && plain_argument(right),
        _ => normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:95:14", None, None),
    }
}

fn inert_local_call(owner: &JavaClass, expr: &JavaExpr) -> bool {
    let JavaExpr::MethodCall {
        target: None,
        method,
        args,
    } = expr
    else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:105:10", None, None)
    };
    let mut candidates = owner
        .methods()
        .iter()
        .filter(|m| m.name() == method && m.arity() == args.len());
    let Some(callee) = candidates.next() else {
        normalizer_feedback::raise(normalizer_feedback::PanicKind::Unexpected, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:112:47", None, None)
    };
    ({
        normalizer_feedback::expect_condition(candidates.next().is_none(), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:115:5");
        true
    }) && ({
        normalizer_feedback::expect_condition(args.iter().all(plain_argument), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:116:12");
        true
    }) && matches!(
        callee.body(),
        Some([] | [JavaStatement::Return(None | Some(JavaExpr::Lit(_)))])
    )
}

fn external_call<'a>(
    owner: &str,
    ports: &'a BTreeMap<String, SourcePort>,
    shadowed: &BTreeSet<&str>,
    expr: &JavaExpr,
) -> Option<(&'a SourcePort, String)> {
    let (receiver, method, args) = match expr {
        JavaExpr::MethodCall {
            target: Some(receiver),
            method,
            args,
        } if ({
            normalizer_feedback::expect_condition(args.iter().all(plain_argument), true, "coverage blind spot: 76f87b862:packages/normalizer/crates/java-frontend/src/admission/external_polling.rs:134:14");
            true
        }) =>
        {
            (receiver.as_ref(), method, args)
        }
        _ => return None,
    };
    let field = match receiver {
        JavaExpr::Ident(name) if !shadowed.contains(name.as_str()) => name,
        JavaExpr::FieldAccess { target, field } if matches!(target.as_ref(), JavaExpr::Ident(name) if name == "this") => {
            field
        }
        _ => return None,
    };
    let port = ports.get(&format!("{owner}.{field}.{method}"))?;
    (port.params.len() == args.len()).then(|| (port, format!("{}.{method}", port.interface)))
}
