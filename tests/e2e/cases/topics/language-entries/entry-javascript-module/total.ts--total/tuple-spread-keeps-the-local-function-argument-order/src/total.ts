function first(left: number, _right: number): number {
    return left;
}
export function total(a: number, b: number): number {
    const pair = [a, b] as const;
    return first(...pair);
}
