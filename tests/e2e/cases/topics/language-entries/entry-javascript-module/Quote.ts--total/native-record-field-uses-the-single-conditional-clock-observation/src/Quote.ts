import * as N from "@normalizer/stdlib";

export function total(flag: boolean, other: number): number {
  const selected = flag ? {amount: N.currentTimeMillis()} : {amount: other};
  return selected.amount;
}
