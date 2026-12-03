//! A small total family of pure static integer recurrences. The source guard
//! proves decreasing distance from a boundary; the base cases describe the first
//! period before the same increment is added on every later step.
use super::fixed_for::literal;
use simulator_parser::{JavaBinOp as B, JavaExpr as E, JavaMethod, JavaStatement as S, JavaType, JavaUnaryOp as U};

pub(crate) enum BasePrice<'a> {
    Literal(i128),
    Body(&'a [S]),
}

pub(crate) struct AffineRecurrence<'a> {
    pub boundary: i128,
    pub base: i128,
    pub step: i128,
    pub increment: i128,
    pub positive_bases: Option<Vec<(i128, BasePrice<'a>)>>,
}

pub(crate) enum Recurrence<'a> {
    Affine(AffineRecurrence<'a>),
    OneStep {
        stop: &'a S,
        base: &'a E,
        argument: &'a E,
        increment: &'a E,
    },
}

fn integral(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Primitive(name) if matches!(name.as_str(), "int" | "long"))
}

// This only recognizes a shifted formal for the stop boundary. Neither the
// guard nor any base price is evaluated by the front end.
fn formal_offset(expr: &E, name: &str) -> Option<i128> {
    match expr {
        E::Ident(formal) if formal == name => Some(0),
        E::BinOp { op: B::Add, left, right } => {
            if let Some(offset) = literal(left) {
                return formal_offset(right, name)?.checked_add(offset);
            }
            formal_offset(left, name)?.checked_add(literal(right)?)
        }
        E::BinOp { op: B::Sub, left, right } => {
            formal_offset(left, name)?.checked_sub(literal(right)?)
        }
        _ => None,
    }
}

fn constant_argument(expr: &E, name: &str) -> Option<i128> {
    if let Some(value) = literal(expr) {
        return Some(value);
    }
    let E::BinOp { op, left, right } = expr else {
        return None;
    };
    match op {
        B::Add => constant_argument(left, name)?.checked_add(constant_argument(right, name)?),
        B::Sub => {
            if let (Some(left), Some(right)) = (formal_offset(left, name), formal_offset(right, name)) {
                return left.checked_sub(right);
            }
            constant_argument(left, name)?.checked_sub(constant_argument(right, name)?)
        }
        _ => None,
    }
}

fn pure_integer(expr: &E, bindings: &[&str]) -> bool {
    match expr {
        E::Ident(name) => bindings.contains(&name.as_str()),
        E::BinOp { op: B::Add | B::Sub | B::Mul, left, right } => {
            pure_integer(left, bindings) && pure_integer(right, bindings)
        }
        E::UnaryOp { op: U::Neg, operand } => pure_integer(operand, bindings),
        literal_expr => literal(literal_expr).is_some(),
    }
}

fn point_price<'a>(body: &'a [S], formal: &str) -> Option<BasePrice<'a>> {
    let (result, bindings) = body.split_last()?;
    let S::Return(Some(result)) = result else {
        return None;
    };
    if bindings.is_empty() {
        if let Some(value) = literal(result) {
            return Some(BasePrice::Literal(value));
        }
    }
    let mut available = vec![formal];
    for binding in bindings {
        let S::VarDecl { java_type, name, initializer: Some(initializer), .. } = binding else {
            return None;
        };
        if !integral(java_type) || !pure_integer(initializer, &available) {
            return None;
        }
        available.push(name);
    }
    pure_integer(result, &available).then_some(BasePrice::Body(body))
}

pub(crate) fn prove(method: &JavaMethod) -> Option<Recurrence<'_>> {
    if !method.is_static() || !integral(method.return_type()) {
        return None;
    }
    let [(parameter, name)] = method.params() else {
        return None;
    };
    if !integral(parameter) {
        return None;
    }
    let is_parameter = |expr: &E| matches!(expr, E::Ident(value) if value == name);
    // Return the boundary of an upper interval or a single point, in either
    // operand order. The parameter's integer domain is already established.
    let base_guard = |cond: &E| {
        let E::BinOp { op, left, right } = cond else {
            return None;
        };
        if let Some(offset) = formal_offset(left, name) {
            if matches!(op, B::Eq | B::Le) {
                return Some((*op == B::Le, literal(right)?.checked_sub(offset)?));
            }
        }
        if matches!(op, B::Eq | B::Ge) {
            return Some((*op == B::Ge, literal(left)?.checked_sub(formal_offset(right, name)?)?));
        }
        None
    };
    let (first, rest) = method.body()?.split_first()?;
    let S::If {
        cond,
        then_block,
        else_block: None,
    } = first
    else {
        return None;
    };
    let (true, boundary) = base_guard(cond)? else {
        return None;
    };
    let [S::Return(Some(base_expr))] = then_block.as_slice() else {
        return None;
    };
    let base = literal(base_expr)?;
    let (last, explicit) = rest.split_last()?;
    let S::Return(Some(E::BinOp {
        op: B::Add,
        left,
        right: increment_expr,
    })) = last
    else {
        return None;
    };
    let E::MethodCall {
        target: None,
        method: callee,
        args,
    } = left.as_ref()
    else {
        return None;
    };
    if callee != method.name() {
        return None;
    }
    let [argument] = args.as_slice() else {
        return None;
    };
    let increment = literal(increment_expr)?;
    if explicit.is_empty() && constant_argument(argument, name).is_some_and(|value| value <= boundary) {
        return Some(Recurrence::OneStep {
            stop: first,
            base: base_expr,
            argument,
            increment: increment_expr,
        });
    }
    let E::BinOp {
        op: B::Sub,
        left,
        right: step,
    } = argument
    else {
        return None;
    };
    if !is_parameter(left) {
        return None;
    }
    let step = literal(step)?;
    if step <= 0 {
        return None;
    }
    let mut covered = std::collections::BTreeMap::new();
    let mut next_point = boundary + 1;
    for statement in explicit {
        let S::If {
            cond,
            then_block,
            else_block: None,
        } = statement
        else {
            return None;
        };
        let (upper, point) = base_guard(cond)?;
        // Earlier returns have consumed the whole lower half-line. An upper
        // guard selects a single additional point only if no lower gap remains.
        let value = point_price(then_block, name)?;
        if point > boundary + step || (upper && point > next_point) {
            return None;
        }
        if point > boundary {
            covered.entry(point).or_insert(value);
            while covered.contains_key(&next_point) {
                next_point += 1;
            }
        }
    }
    // The last point of the first period falls directly on the lower base.
    // An explicit return there can override that default like any other point.
    let uniform = increment % step == 0
        && next_point >= boundary + step
        && covered
            .iter()
            .all(|(&point, value)| matches!(value, BasePrice::Literal(value)
                if *value - base == (point - boundary) * (increment / step)));
    let positive_bases = (!uniform).then(|| {
        covered
            .into_iter()
            .filter(|(_, value)| !matches!(value, BasePrice::Literal(value) if *value == base + increment))
            .map(|(point, value)| (point - boundary, value))
            .collect()
    });
    Some(Recurrence::Affine(AffineRecurrence {
        boundary,
        base,
        step,
        increment,
        positive_bases,
    }))
}
