export function pair(amount: number, urgent: boolean): readonly number[] {
    const rate = amount < 0 ? 1 : amount > 100 ? 3 : 2;
    return [rate, urgent ? 7 : 9];
}
