import * as N from "@normalizer/stdlib";

export function roundPrice(value: number): number {
  return N.round(value, 2, N.HALF_UP);
}
