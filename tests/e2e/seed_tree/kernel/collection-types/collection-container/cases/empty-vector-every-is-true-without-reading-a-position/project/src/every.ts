export function empty(): boolean {
  const values: readonly number[] = [];
  return values.every(value => value > 0);
}
