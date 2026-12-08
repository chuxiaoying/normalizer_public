export function alwaysFalse(values: readonly number[]): boolean {
  return values.every(_value => false);
}
