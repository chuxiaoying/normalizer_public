import * as N from '@normalizer/stdlib';

export function check(): boolean {
  return N.vectorEvery([], (value, index) => value > index);
}
