import * as N from "@normalizer/stdlib";

export function concatenated(values: readonly number[]): boolean {
  return N.vectorEvery([...values, 2], (_value, index) => index >= 0);
}
