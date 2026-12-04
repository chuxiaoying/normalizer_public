function selectCallback(enabled: boolean, seed: number): ((value: number) => number) | null {
    return enabled ? (value: number) => seed - value : (value: number) => value - seed;
}
export function total(enabled: boolean, seed: number, value: number): number {
    return selectCallback(enabled, seed)?.(value) ?? 2;
}
