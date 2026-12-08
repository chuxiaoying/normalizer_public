export function guarded(input: { amount: number | null; fallback: number }): number {
  if (input.amount === null) return input.fallback;
  return input.amount;
}
