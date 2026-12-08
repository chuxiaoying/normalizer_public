export function guardedLocal(input: { amount: number | null; fallback: number }): number {
  const amount = input.amount;
  if (amount === null) return input.fallback;
  return amount;
}
