export function check(values: readonly number[]): boolean {
  if (values.length === 1) {
    return [7, ...values].every((value, index) => value + index > 1);
  }
  return false;
}
