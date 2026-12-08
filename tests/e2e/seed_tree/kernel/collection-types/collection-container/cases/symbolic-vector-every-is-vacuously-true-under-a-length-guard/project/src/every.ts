export function check(values: readonly number[]): boolean {
  if (values.length === 0) {
    return values.every((_value, index) => index < 0);
  }
  return false;
}
