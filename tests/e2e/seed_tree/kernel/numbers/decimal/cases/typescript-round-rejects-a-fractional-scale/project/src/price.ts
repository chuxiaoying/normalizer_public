import * as N from "@normalizer/stdlib";

export function roundPrice(price: number): number {
  return N.round(price, 1.25, N.HALF_UP);
}
