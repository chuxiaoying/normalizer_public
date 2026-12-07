interface Quote { "amount": number }
export function run(quote: Quote): boolean { return quote.amount === quote["amount"]; }
