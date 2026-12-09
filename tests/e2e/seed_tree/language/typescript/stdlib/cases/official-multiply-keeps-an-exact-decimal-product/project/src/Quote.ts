import * as DecimalOps from "@normalizer/stdlib";

export function exact(): number {
  return DecimalOps.multiply(0.1, 0.2);
}
