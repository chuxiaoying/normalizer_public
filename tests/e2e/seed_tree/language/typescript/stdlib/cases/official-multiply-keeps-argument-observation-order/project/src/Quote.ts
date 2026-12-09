import * as N from "@normalizer/stdlib";

export function observe(): number {
  return N.multiply(N.currentTimeMillis() + 7, N.currentTimeMillis());
}
