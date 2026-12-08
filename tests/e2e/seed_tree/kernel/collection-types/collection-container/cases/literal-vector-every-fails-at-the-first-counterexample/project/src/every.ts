export function finiteFailure(): boolean {
  const values: readonly number[] = [1, 2, 3];
  return values.every((value, index) => value !== 2 && index < 3);
}
