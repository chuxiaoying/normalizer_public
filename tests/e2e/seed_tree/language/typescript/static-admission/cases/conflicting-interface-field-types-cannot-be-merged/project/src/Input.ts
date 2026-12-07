interface Quote { amount: number }
interface Quote { amount: string }
export function run(quote: Quote): number { return quote.amount; }
