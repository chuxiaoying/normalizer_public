import * as N from "@normalizer/stdlib";

export function join(middle: readonly number[]): readonly number[] {
  return N.vectorConcat(N.vectorConcat([1, 1], middle), N.vectorConcat([], [3]));
}
