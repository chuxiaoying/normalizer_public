export function coalesce(input: { amount: number | null; fallback: number }): number {
  return input.amount ?? input.fallback;
}
