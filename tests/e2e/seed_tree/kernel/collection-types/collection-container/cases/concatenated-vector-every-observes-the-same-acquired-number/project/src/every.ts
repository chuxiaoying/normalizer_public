import * as N from "@normalizer/stdlib";

export function check(values: readonly number[]): boolean {
  return N.vectorEvery([...values, 2], (value, index) => N.sameNumber(value, value) && index >= 0);
}
