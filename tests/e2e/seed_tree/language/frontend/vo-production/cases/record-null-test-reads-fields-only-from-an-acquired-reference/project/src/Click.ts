/** @N entryState */
const invoice = {total: 0};
interface Input {
    amount: number;
}
export function onClick(input: Input | null): void {
    invoice.total = null === input ? 5 : input.amount;
}
