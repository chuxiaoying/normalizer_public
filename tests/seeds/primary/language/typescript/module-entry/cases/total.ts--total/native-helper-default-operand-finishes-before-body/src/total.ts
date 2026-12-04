function requirePass(value: number): number {
    if (value === 0) throw new TypeError("zero");
    return value;
}
function choose(value: number, obtained: number = requirePass(value)): number {
    if (obtained === 5) return 2;
    return obtained;
}
export function total(value: number): number {
    return choose(value);
}
