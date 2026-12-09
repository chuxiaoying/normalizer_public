import * as N from "@normalizer/stdlib";

/** @N entryState */
const quote = {amount: 0, places: 2};

/** @N componentProp Price#main.amount */
export function amount(): number {
  return N.round(quote.amount, quote.places, N.HALF_UP);
}
