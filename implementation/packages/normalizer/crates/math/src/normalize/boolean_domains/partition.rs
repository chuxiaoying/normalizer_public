// Look for F(left,right) = gate(L(left), R(right)). Its truth matrix has
// exactly two distinct rows and two distinct columns. The row/column classes
// directly give the two smaller functions, including their assignment order.
pub(super) fn offsets(mut axes: usize) -> Vec<usize> {
    let mut result = vec![0];
    while axes != 0 {
        let bit = axes & axes.wrapping_neg();
        for i in 0..result.len() {
            result.push(result[i] | bit);
        }
        axes ^= bit;
    }
    result
}

pub(super) fn split_gate(
    value: impl Fn(usize) -> bool,
    left: &[usize],
    right: &[usize],
) -> Option<(Vec<bool>, Vec<bool>, u8)> {
    let other = *left
        .iter()
        .skip(1)
        .find(|&&x| right.iter().any(|&y| value(x | y) != value(y)))?;
    let column = |y| u8::from(value(y)) | (u8::from(value(other | y)) << 1);
    let first = column(0);
    let second = right.iter().map(|&y| column(y)).find(|&c| c != first)?;
    if right
        .iter()
        .any(|&y| column(y) != first && column(y) != second)
    {
        return None;
    }
    let pivot = *right.iter().find(|&&y| value(y) != value(other | y))?;
    let mut classes = Vec::with_capacity(left.len());
    for &x in left {
        let class = value(x | pivot) != value(pivot);
        let reference = if class { other } else { 0 };
        if right.iter().any(|&y| value(x | y) != value(reference | y)) {
            return None;
        }
        classes.push(class);
    }
    Some((
        classes,
        right.iter().map(|&y| column(y) != first).collect(),
        first | (second << 2),
    ))
}
