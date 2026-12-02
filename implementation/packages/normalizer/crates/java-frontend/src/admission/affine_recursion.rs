//! A small total family of pure static integer recurrences. The source guard
//! proves decreasing distance from a boundary; the base cases describe the first
//! period before the same increment is added on every later step.
use simulator_parser::{JavaBinOp as B, JavaExpr as E, JavaMethod, JavaStatement as S, JavaType};

pub(crate) struct AffineRecurrence {
    pub boundary: i128,
    pub base: i128,
    pub step: i128,
    pub increment: i128,
    pub positive_bases: Option<Vec<(i128, i128)>>,
}

pub(crate) fn prove(method: &JavaMethod) -> Option<AffineRecurrence> {
    let int = |ty: &JavaType| matches!(ty, JavaType::Primitive(name) if matches!(name.as_str(), "int" | "long"));
    if !method.is_static() || !int(method.return_type()) {
        return None;
    }
    let [(parameter, name)] = method.params() else {
        return None;
    };
    if !int(parameter) {
        return None;
    }
    let is_parameter = |expr: &E| matches!(expr, E::Ident(value) if value == name);
    let literal = |expr: &E| super::integer_token(expr).map(i128::from);
    // Return the boundary of an upper interval or a single point, in either
    // operand order. The parameter's integer domain is already established.
    let base_guard = |cond: &E| {
        let E::BinOp { op, left, right } = cond else {
            return None;
        };
        match op {
            B::Eq | B::Le if is_parameter(left) => Some((*op == B::Le, literal(right)?)),
            B::Eq | B::Ge if is_parameter(right) => Some((*op == B::Ge, literal(left)?)),
            _ => None,
        }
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
        let [S::Return(Some(value))] = then_block.as_slice() else {
            return None;
        };
        // Earlier returns have consumed the whole lower half-line. An upper
        // guard selects a single additional point only if no lower gap remains.
        let value = literal(value)?;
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
            .all(|(&point, &value)| value - base == (point - boundary) * (increment / step));
    let positive_bases = (!uniform).then(|| {
        covered
            .into_iter()
            .filter(|(_, value)| *value != base + increment)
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
