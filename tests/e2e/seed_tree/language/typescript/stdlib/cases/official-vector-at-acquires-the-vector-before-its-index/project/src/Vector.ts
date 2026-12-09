import * as N from "@normalizer/stdlib";

export function read(): number {
  return N.vectorAt([8, 3, N.currentTimeMillis()] as const, N.length([N.currentTimeMillis(), 7]));
}
