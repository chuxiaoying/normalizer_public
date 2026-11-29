import * as N from "@normalizer/stdlib";

/** @N entryState */
const state: {matches: boolean} = {matches: false};

function left(): string {
  throw "left failed";
}

function right(): string {
  const sampled = N.currentTimeMillis();
  return sampled > 0 ? "after" : "before";
}

export function toggleDetails(): void {
  state.matches = left() === right();
}
