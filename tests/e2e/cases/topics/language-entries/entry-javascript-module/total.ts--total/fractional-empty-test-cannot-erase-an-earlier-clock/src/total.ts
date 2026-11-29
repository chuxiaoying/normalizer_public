import * as N from "@normalizer/stdlib";

export function total(x: number): boolean {
  N.currentTimeMillis();
  return x > 0.5 && x <= 0.50;
}
