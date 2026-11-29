type Quote = { amount: number };
export function total(preferred: boolean, primary: Quote, backup: Quote): number {
  const selected = preferred ? primary : backup;
  return selected.amount;
}
