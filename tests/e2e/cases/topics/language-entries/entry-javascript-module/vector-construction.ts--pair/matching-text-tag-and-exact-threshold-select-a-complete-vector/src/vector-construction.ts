export function pair(label: string, amount: number, estimate: number): readonly number[] {
    const qualifies = label === "urgent" && amount > 0;
    return qualifies ? [amount, 2] : [estimate, 1];
}
