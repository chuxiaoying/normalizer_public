import * as N from "@normalizer/stdlib";

export function total(useA: boolean, useC: boolean, a: number, b: number, c: number, d: number): number {
  const left = useA ? a : b;
  const right = useC ? c : d;
  if (left > right) return N.currentTimeMillis();
  return 0;
}
