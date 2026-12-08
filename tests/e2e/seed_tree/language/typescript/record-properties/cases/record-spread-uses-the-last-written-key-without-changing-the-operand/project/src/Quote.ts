type Quote = { readonly amount: number; readonly fee: number };
export function total(input: Quote): number {
    const copy = { ...input, amount: 4 };
    return copy.amount + input.amount;
}
