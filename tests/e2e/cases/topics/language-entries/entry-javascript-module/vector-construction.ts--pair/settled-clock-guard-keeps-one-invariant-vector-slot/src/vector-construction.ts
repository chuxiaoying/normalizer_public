import * as N from "@normalizer/stdlib";

export function pair(cutoff: number): readonly number[] {
  const sampled = N.currentTimeMillis();
  return sampled < cutoff ? [1, 2] : [1, 3];
}
