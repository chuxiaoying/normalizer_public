export function total(value: number): number {
    const selected: (() => number) | null = () => value + 3;
    return selected?.() ?? 2;
}
