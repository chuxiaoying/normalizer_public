function defaultAmount(enabled: boolean): number {
    if (!enabled) throw "no fallback";
    return 7;
}
export function amountFor(amount: number | null, enabled: boolean): number {
    return amount ?? defaultAmount(enabled);
}
