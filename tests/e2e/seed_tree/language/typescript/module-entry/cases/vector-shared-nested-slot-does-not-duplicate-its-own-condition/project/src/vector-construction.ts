export function pair(enabled: boolean, settled: boolean, amount: number): readonly number[] {
  return enabled ? [settled ? amount : 0, 1] : [settled ? amount : 0, 2];
}
