import * as N from "@normalizer/stdlib";

/** @N entryState */
const state: {matches: boolean} = {matches: false};

function left(blocked: boolean): string {
  if (blocked) throw "left failed";
  return "after";
}

function right(): string {
  const sampled = N.currentTimeMillis();
  return "after";
}

export function toggleDetails(blocked: boolean): void {
  state.matches = left(blocked) === right();
}
