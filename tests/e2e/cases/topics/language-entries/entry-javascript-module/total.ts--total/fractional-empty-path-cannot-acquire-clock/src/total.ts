import * as N from "@normalizer/stdlib";

export function total(x: number): number {
  if (x > 0.5 && x <= 0.25) return N.currentTimeMillis();
  return 0;
}
