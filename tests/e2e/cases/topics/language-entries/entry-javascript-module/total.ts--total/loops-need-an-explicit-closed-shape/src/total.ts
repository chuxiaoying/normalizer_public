export function total(amount: number): number {
  if (amount < 1 || amount >= 3) return amount;
  let current = amount;
  while (current < 3) current++;
  return current;
}
