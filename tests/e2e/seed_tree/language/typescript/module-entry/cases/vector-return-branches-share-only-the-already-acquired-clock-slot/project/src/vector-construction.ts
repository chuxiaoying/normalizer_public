import * as N from "@normalizer/stdlib";

export function pair(flag: boolean): readonly number[] {
  const first = N.currentTimeMillis();
  if (flag) return [first, N.currentTimeMillis()];
  return [first, first];
}
