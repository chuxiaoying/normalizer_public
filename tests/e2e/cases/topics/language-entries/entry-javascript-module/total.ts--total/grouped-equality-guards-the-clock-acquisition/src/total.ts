import * as N from "@normalizer/stdlib";

export function total(actualReady: boolean, expectedReady: boolean, actualOpen: boolean, expectedOpen: boolean): number {
  if ((actualReady === expectedReady) === (actualOpen === expectedOpen)) {
    return N.currentTimeMillis();
  }
  return 0;
}
