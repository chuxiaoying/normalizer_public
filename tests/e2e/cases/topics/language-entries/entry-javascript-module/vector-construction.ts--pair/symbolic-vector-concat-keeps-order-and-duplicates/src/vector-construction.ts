export function pair(left: readonly number[], right: readonly number[]): readonly number[] {
  const first = [...left, 2];
  return [...first, 2, ...right];
}
