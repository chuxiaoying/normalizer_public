import * as N from "@normalizer/stdlib";
function stop(): number { throw new TypeError("missing price"); }
export function total(): boolean {
  return "price" in ({ clock: N.currentTimeMillis(), price: stop() });
}
