import * as N from "@normalizer/stdlib";

export function pair(flag: boolean): readonly number[] {
  const first = N.currentTimeMillis();
  const second = flag ? N.currentTimeMillis() : first;
  return [first, second];
}
