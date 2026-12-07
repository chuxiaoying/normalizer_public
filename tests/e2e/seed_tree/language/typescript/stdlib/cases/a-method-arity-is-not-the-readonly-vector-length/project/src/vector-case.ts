export function choose(values: readonly number[]): number {
  return values.map.length === 1 ? 7 : 11;
}
