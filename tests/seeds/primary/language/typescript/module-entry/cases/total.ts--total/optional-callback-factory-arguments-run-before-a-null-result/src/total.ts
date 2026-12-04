function selectCallback(_seed: string): ((value: number) => number) | null {
    return null;
}
export function total(text: string): number {
    return selectCallback(text.trim())?.(7) ?? 2;
}
