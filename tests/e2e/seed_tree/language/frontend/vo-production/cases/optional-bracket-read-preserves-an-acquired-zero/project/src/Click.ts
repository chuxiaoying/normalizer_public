/** @N entryState */
const invoice = {total: 0};
type Input = { amount: number };
export function onClick(input: Input | null): void {
    invoice.total = input?.[("amount")] ?? 5;
}
