import * as N from "@normalizer/stdlib";

export function pair(deadline: number, weekend: boolean): readonly number[] {
  const now = N.currentTimeMillis();
  return [now < deadline ? 20 : 0, weekend ? 5 : 2];
}
