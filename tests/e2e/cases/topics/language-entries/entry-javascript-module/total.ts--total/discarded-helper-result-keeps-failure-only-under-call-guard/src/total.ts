function requirePass(value: number): number {
    if (value === 0) throw new TypeError("zero");
    return value;
}
export function total(value: number, enabled: boolean): number {
    if (enabled) {
        requirePass(value) + 1;
    }
    return value;
}
