type Quote = { readonly amount: number; readonly fee: number };
export function total(input: Quote): number {
    const { amount: charged } = input;
    return charged;
}
