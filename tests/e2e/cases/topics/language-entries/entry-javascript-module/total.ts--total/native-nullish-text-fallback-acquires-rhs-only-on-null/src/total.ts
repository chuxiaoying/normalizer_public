import * as N from "@normalizer/stdlib";

function fallback(): string {
  N.currentTimeMillis();
  return "fallback";
}

export function total(memo: string | null): string {
  return memo ?? fallback();
}
