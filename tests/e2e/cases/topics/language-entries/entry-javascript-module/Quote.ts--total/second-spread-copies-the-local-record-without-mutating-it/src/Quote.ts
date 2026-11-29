type Quote = { readonly amount: number; readonly fee: number };
export function total(input: Quote): boolean {
    const initial = { ...input, amount: 4 };
    const copy = { ...initial, fee: input.amount };
    return copy.amount === 4 && copy.fee !== initial.fee;
}
