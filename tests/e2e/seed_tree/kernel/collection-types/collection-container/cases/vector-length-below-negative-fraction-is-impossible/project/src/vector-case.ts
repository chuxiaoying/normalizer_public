export function choose(values: readonly number[]): number {
  return values.length <= -0.25 ? 7 : 11;
}
