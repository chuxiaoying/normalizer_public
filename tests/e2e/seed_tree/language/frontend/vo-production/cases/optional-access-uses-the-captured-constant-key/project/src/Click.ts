/** @N entryState */
const invoice = {total: 0};
type Input = { amount: number };
export function onClick(input: Input | null): void {
    const key = "amount";
    invoice.total = input?.[key] ?? 5;
}
