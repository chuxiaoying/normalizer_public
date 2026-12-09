import * as N from "@normalizer/stdlib";

/** @N entryState */
const counter = {amount: 0};

export function onClick(price: number, whole: boolean): void {
  counter.amount = N.round(price, whole ? 0 : 2, N.HALF_UP);
}
