import * as N from "@normalizer/stdlib";

/** @N entryState */
const quote = {amount: 0, whole: false};

/** @N componentProp Price#main.amount */
export function amount(): number {
  const raw = quote.amount;
  return N.round(raw, quote.whole ? 0 : 2, N.HALF_UP);
}
