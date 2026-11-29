import * as N from "@normalizer/stdlib";

function stop(): number {
  throw new TypeError("stop");
}

export function pair(): readonly number[] {
  return [N.currentTimeMillis(), stop()];
}
