import * as N from "@normalizer/stdlib";

export function roundPrice(price: number): number {
  const HALF_UP = "HALF_UP";
  return N.round(price, 2, HALF_UP);
}
