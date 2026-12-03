//! A small total family of pure static integer recurrences. The source guard
//! proves decreasing distance from a boundary; the base cases describe the first
//! period before the same increment is added on every later step.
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

fn integral(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Primitive(name) if matches!(name.as_str(), "int" | "long"))
}

fn literal(expr: &E) -> Option<i128> {
    super::integer_token(expr).map(i128::from)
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

pub(crate) fn prove(method: &JavaMethod) -> Option<AffineRecurrence<'_>> {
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
    let [S::Return(Some(base))] = then_block.as_slice() else {
        return None;
    };
    let base = literal(base)?;
    let (last, explicit) = rest.split_last()?;
    let S::Return(Some(E::BinOp {
        op: B::Add,
        left,
        right,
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
    let [E::BinOp {
        op: B::Sub,
        left,
        right: step,
    }] = args.as_slice()
    else {
        return None;
    };
    if !is_parameter(left) {
        return None;
    }
    let step = literal(step)?;
    let increment = literal(right)?;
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
    Some(AffineRecurrence {
        boundary,
        base,
        step,
        increment,
        positive_bases,
    })
}
