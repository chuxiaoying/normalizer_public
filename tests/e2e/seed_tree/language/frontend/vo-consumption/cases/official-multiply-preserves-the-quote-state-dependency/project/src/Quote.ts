import * as DecimalOps from "@normalizer/stdlib";

/** @N entryState */
const quote = {amount: 0};

/** @N componentProp Price#main.amount */
export function amount(): number {
  return DecimalOps.multiply(quote.amount, 0.2);
}
