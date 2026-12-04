import * as N from "@normalizer/stdlib";

/** @N entryState */
const counter = { count: 0 };

function first(fail: boolean): number {
  counter.count = 1;
  if (fail) throw "stopped";
  return 0;
}

function update(): number {
  counter.count = 2;
  const observed = N.currentTimeMillis();
  return counter.count;
}

function twice(value: number): number {
  return value + value;
}

function second(ignored: number, used: number): number {
  return used;
}

export function onClick(fail: boolean): void {
  counter.count = second(first(fail), twice(update()));
}
