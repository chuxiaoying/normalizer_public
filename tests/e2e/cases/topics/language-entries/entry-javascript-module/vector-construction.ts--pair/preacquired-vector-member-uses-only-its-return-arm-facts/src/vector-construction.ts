export function pair(gate: boolean, left: number, right: number): readonly number[] {
  const kept: readonly number[] = [gate ? left : right, 7];
  if (gate) return kept;
  return [right, 9];
}
