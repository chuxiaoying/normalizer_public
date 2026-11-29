import * as N from "@normalizer/stdlib";

export function pair(enabled: boolean): readonly number[] {
  const head = N.currentTimeMillis() + 1;
  return enabled ? [head, 2] : [head, 3];
}
