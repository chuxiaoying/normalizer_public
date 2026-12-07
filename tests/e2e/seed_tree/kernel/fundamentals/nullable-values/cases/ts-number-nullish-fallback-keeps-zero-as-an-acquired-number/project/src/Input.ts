export function amountFor(amount: number | null, fallback: number): number {
    return amount ?? fallback;
}
