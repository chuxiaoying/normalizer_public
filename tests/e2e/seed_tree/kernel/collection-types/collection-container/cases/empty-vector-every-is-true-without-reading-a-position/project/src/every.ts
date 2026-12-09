import * as N from "@normalizer/stdlib";

export function empty(): boolean {
  const values: readonly number[] = [];
  return N.vectorEvery(values, value => value > 0);
}
