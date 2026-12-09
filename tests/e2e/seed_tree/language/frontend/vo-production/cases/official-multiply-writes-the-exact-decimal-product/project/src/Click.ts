import * as DecimalOps from "@normalizer/stdlib";

/** @N entryState */
const counter = {amount: 0};

export function onClick(): void {
  counter.amount = DecimalOps.multiply(0.1, 0.2);
}
