import * as N from "@normalizer/stdlib";

export function pair(urgent: boolean, estimate: number): readonly number[] {
  const sample = N.currentTimeMillis();
  return urgent ? [1, estimate] : [1, sample > 0 ? 9 : 11];
}
