export function pair(enabled: boolean, amount: number, estimate: number): readonly number[] {
    const choose = !enabled && amount > 0;
    return choose ? [amount, 4] : [estimate, 7];
}
