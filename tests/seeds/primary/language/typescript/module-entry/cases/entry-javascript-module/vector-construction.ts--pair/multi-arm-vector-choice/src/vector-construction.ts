export function pair(a: boolean, b: boolean): readonly number[] {
  if (a) return [1];
  if (b) return [2];
  return [3];
}
