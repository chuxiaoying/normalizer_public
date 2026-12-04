function selectCallback(seed: number): ((value: number) => number) | null {
    return (value: number) => seed - value;
}
export function total(seed: number, value: number): number {
    return selectCallback(seed)?.(value) ?? 2;
}
