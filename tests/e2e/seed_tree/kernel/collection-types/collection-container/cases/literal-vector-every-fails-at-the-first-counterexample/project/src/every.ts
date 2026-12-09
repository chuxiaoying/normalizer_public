import * as N from "@normalizer/stdlib";

export function finiteFailure(): boolean {
  const values: readonly number[] = [1, 2, 3];
  return N.vectorEvery(values, (value, index) => value !== 2 && index < 3);
}
