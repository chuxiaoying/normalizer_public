import * as N from "@normalizer/stdlib";

export function size(): number {
  return N.length([N.currentTimeMillis(), "note", N.currentTimeMillis()] as const);
}
