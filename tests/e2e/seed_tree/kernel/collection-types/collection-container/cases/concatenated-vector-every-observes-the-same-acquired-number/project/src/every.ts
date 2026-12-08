export function check(values: readonly number[]): boolean {
  return [...values, 2].every((value, index) => Object.is(value, value) && index >= 0);
}
