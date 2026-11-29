type Quote = { fee?: number; tip: number };

export function total(enabled: boolean, amount: number): number {
  const quote: Quote = enabled ? { fee: amount, tip: 2 } : { tip: 3 };
  const { fee = 7, tip } = quote;
  return fee + tip;
}
