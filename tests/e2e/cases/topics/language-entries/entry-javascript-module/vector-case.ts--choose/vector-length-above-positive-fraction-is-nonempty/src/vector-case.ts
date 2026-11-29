export function choose(values: readonly number[]): number {
  return values.length >= 0.75 ? 7 : 11;
}
