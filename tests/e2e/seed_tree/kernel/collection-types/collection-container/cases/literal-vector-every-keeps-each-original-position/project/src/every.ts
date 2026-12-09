import * as N from "@normalizer/stdlib";

export function sequence(): boolean {
  const values: readonly number[] = [1, 2];
  return N.vectorEvery(values, (value, index) => value === index + 1);
}
