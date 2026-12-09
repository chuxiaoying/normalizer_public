import * as N from "@normalizer/stdlib";

export function roundPrice(): number {
  const scale = -1;
  return N.round(-25, scale, N.HALF_EVEN);
}
