import * as N from "@normalizer/stdlib";

export function caption(): string {
  return `${N.currentTimeMillis() === 0 ? "left-zero" : "left-other"}:${N.currentTimeMillis() === 1 ? "right-one" : "right-other"}`;
}
