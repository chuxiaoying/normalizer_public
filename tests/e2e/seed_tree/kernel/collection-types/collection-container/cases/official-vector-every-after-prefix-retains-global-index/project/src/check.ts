import * as N from '@normalizer/stdlib';

export function check(values: readonly number[]): boolean {
  if (values.length === 1) {
    return N.vectorEvery([7, ...values], (value, index) => value + index > 1);
  }
  return false;
}
