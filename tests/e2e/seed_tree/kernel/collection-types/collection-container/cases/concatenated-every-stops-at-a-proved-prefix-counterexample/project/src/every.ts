import * as N from "@normalizer/stdlib";

export function check(values: readonly number[], limit: number): boolean {
  if (limit < 0) {
    return N.vectorEvery([limit, ...values], value => value >= 0);
  }
  return true;
}
