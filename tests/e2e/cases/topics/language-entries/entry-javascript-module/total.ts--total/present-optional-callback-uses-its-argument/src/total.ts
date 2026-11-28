function selectCallback(): ((value: number) => number) | null {
    return (value: number) => value + 1;
}
export function total(value: number): number {
    return selectCallback()?.(value) ?? 2;
}
