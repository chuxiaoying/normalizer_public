import * as N from "@normalizer/stdlib";

/** @N entryState */
const state: {caption: string} = {caption: ""};

function backup(): string {
  const sampled = N.currentTimeMillis();
  return "backup";
}

export function replaceNotice(): void {
  const current: string | null = "known";
  state.caption = current ?? backup();
}
