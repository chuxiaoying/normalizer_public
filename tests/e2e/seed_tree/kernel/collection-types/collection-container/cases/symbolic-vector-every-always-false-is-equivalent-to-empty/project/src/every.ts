import * as N from "@normalizer/stdlib";

export function alwaysFalse(values: readonly number[]): boolean {
  return N.vectorEvery(values, _value => false);
}
