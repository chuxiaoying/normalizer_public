import * as N from "@normalizer/stdlib";

export function roundPrice(price: number, whole: boolean): number {
  return N.round(price, whole ? 0 : 2, N.HALF_UP);
}
