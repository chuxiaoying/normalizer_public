export function check(values: readonly number[]): boolean {
  return values.length > 1 && values[1] > 10;
}
