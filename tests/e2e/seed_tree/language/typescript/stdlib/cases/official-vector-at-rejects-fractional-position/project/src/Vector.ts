import * as N from "@normalizer/stdlib";

export function read(): number {
  return N.vectorAt([2, 3], 0.5);
}
