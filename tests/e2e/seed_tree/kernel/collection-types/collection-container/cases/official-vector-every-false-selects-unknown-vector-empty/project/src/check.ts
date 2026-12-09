import * as N from '@normalizer/stdlib';

export function check(values: readonly number[]): boolean {
  return N.vectorEvery(values, () => false);
}
