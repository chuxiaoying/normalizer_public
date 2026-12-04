interface Quote { amount: number }

export function total(quote: Quote): boolean {
  return quote.amount + quote.amount === 3;
}
