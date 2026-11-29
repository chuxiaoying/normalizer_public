import * as N from "@normalizer/stdlib";

function acquire(memo: string | null): string | null {
  N.currentTimeMillis();
  return memo;
}

function fallback(): string {
  N.currentTimeMillis();
  return "fallback";
}

export function total(memo: string | null): string {
  return acquire(memo) ?? fallback();
}
