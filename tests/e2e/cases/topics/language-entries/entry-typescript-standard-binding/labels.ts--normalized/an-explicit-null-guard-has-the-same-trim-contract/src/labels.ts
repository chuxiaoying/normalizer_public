import * as N from "@normalizer/stdlib";

export function normalized(raw: string | null): string | null {
  return raw === null ? null : N.trim(raw);
}
