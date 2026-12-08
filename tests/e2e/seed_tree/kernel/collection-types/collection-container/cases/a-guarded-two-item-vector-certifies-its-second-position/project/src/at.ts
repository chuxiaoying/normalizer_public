export function check(values: readonly number[], ready: boolean): boolean {
  if (ready && values.length === 2) {
    return values[1] > 0;
  }
  return false;
}
