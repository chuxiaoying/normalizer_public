function selectCallback(enabled: boolean, seed: number): ((value: number) => number) | null {
    return !enabled ? null : (value: number) => seed - value;
}
export function total(enabled: boolean, seed: number, value: number): number {
    return selectCallback(enabled, seed)?.(value) ?? 2;
}
