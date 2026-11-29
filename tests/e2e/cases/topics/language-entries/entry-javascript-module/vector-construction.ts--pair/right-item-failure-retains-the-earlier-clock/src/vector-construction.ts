import * as N from "@normalizer/stdlib";

function selected(failed: boolean): number {
  if (failed) throw new Error("first");
  return 7;
}

export function pair(failed: boolean): readonly number[] {
  return [N.currentTimeMillis(), selected(failed)];
}
