import * as N from "@normalizer/stdlib";

export function pair(urgent: boolean, audited: boolean, estimate: number): readonly number[] {
  const sample = N.currentTimeMillis();
  return urgent ? [1, estimate] : [1, audited ? 9 : sample];
}
