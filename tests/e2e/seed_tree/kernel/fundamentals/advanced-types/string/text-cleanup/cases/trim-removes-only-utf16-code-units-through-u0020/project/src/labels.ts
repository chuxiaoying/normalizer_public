import * as N from "@normalizer/stdlib";

export function normalized(): string | null {
  return N.trim("\u001F\u0020!a b\u2003\u0020\u001F");
}
