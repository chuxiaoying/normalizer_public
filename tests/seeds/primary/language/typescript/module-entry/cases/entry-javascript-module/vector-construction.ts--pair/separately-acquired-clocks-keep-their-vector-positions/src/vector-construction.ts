import * as N from "@normalizer/stdlib";

export function pair(): readonly number[] {
  return [N.currentTimeMillis(), N.currentTimeMillis()];
}
