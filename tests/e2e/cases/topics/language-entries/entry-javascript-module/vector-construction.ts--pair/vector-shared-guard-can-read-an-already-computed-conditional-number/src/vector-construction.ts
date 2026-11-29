export function pair(enabled: boolean, settled: boolean, amount: number): readonly number[] {
  return [(enabled && (settled ? amount : 0) > 0.5) ? 1 : 2, (enabled && (settled ? amount : 0) > 0.5) ? 4 : 5];
}
