export function check(values: readonly number[], limit: number): boolean {
  if (limit < 0) {
    return [limit, ...values].every(value => value >= 0);
  }
  return true;
}
