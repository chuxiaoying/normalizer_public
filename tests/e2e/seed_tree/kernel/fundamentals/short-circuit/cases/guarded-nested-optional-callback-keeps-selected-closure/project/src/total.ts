function select(enabled: boolean, prefer: boolean): ((value: number) => number) | null {
    return enabled ? (prefer ? (value: number) => value + 1 : (value: number) => value + 2) : null;
}

export function total(enabled: boolean, prefer: boolean): number {
    if (!enabled) return 3;
    return select(enabled, prefer)?.(10) ?? 4;
}
