import * as N from "@normalizer/stdlib";

function verify(fail: boolean): number {
  if (fail) throw new TypeError("quote unavailable");
  return N.currentTimeMillis();
}

export function total(fail: boolean): number {
  const quote: { checked: number; fee?: number } = { checked: verify(fail) };
  const { fee = N.currentTimeMillis() } = quote;
  return fee;
}
