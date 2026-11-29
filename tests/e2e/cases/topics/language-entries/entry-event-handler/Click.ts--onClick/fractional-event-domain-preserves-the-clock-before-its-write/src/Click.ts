import * as N from "@normalizer/stdlib";
/** @N entryState */
const counter = {count: 0};

export function onClick(value: number): void {
  counter.count = value > 0 && value < 1 ? N.currentTimeMillis() : 0;
}
