export function pair(enabled: boolean, settled: boolean, amount: number): readonly number[] {
  return [(amount < 0.5) ? 1 : 2, (amount >= 0.5) ? 9 : 11];
}
