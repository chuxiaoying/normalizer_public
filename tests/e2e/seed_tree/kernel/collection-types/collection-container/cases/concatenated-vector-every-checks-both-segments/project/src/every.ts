export function concatenated(values: readonly number[]): boolean {
  return [...values, 2].every((_value, index) => index >= 0);
}
