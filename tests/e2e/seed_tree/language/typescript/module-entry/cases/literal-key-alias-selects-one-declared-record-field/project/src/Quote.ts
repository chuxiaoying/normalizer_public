type Quote = { readonly amount: number; readonly fee: number };
export function total(input: Quote): number {
    const key = "amount" as const;
    return input[key];
}
