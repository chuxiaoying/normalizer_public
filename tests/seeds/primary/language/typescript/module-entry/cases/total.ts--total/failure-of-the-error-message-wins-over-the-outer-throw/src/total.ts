import * as N from "@normalizer/stdlib";

function message(): string {
  throw new Error("message unavailable");
}

export function total(reject: boolean): number {
  const captured = N.currentTimeMillis();
  if (reject) throw new TypeError(message());
  return captured;
}
