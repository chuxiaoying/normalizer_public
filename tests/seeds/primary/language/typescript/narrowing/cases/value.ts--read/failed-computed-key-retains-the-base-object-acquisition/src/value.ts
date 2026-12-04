import * as N from "@normalizer/stdlib";

function unavailableKey(): "price" {
  throw new Error("invalid key");
}

export function read(fail: boolean): number {
  if (fail) {
    const selected = ({price: 5, sampledAt: N.currentTimeMillis()})[unavailableKey()];
    return selected;
  }
  return 7;
}
