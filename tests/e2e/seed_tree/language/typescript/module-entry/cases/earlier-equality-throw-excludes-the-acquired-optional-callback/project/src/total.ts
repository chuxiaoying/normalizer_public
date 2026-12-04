function select(a: boolean, b: boolean): ((value: number) => number) | null {
    return a && a === b ? (value: number) => value + 10 : null;
}

function checked(a: boolean, b: boolean): number {
    if (a === b) throw new TypeError("equal inputs");
    return 7;
}

export function total(a: boolean, b: boolean): number {
    const callback = select(a, b);
    const value = checked(a, b);
    if (!a) return 3;
    return callback?.(value) ?? 4;
}
