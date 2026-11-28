export function total(enabled: boolean): number {
    const row = enabled ? { amount: 6 } : null;
    return row?.amount ?? 2;
}
