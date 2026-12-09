import * as N from "@normalizer/stdlib";

export function read(input: readonly number[]): number {
  if (N.length(input) > 0) return N.vectorAt(input, 0);
  return -1;
}
