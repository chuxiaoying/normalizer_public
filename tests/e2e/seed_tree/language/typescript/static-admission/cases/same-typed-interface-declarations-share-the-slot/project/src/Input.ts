interface Quote { amount: number }
interface Quote { amount: number; fee: number }
export function run(quote: Quote): number { return quote.amount - quote.fee; }
