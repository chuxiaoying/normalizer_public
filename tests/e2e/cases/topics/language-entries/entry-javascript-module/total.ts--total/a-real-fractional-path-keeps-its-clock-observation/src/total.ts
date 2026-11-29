import * as N from "@normalizer/stdlib";

export function total(x: number): number {
  if (x > 0 && x < 1) return N.currentTimeMillis();
  return 0;
}
