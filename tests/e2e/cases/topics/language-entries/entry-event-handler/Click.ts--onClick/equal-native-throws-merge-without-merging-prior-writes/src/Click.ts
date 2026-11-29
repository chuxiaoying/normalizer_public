import * as N from "@normalizer/stdlib";

/** @N entryState */
const counter = { count: 0 };

export function onClick(first: boolean, second: boolean): void {
  counter.count = 1;
  if (first) throw "stop";
  counter.count = 2;
  if (second) throw "stop";
  counter.count = 3;
}
