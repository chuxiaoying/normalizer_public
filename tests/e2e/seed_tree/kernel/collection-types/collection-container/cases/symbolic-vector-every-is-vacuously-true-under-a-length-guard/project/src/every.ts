import * as N from "@normalizer/stdlib";

export function check(values: readonly number[]): boolean {
  if (values.length === 0) {
    return N.vectorEvery(values, (_value, index) => index < 0);
  }
  return false;
}
