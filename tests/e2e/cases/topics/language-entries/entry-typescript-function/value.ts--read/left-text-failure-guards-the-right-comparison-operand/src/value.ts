import * as N from "@normalizer/stdlib";

function select(failed: boolean): string {
  if (failed) throw new Error("first");
  return "tag";
}

function observed(): string {
  N.currentTimeMillis();
  return "tag";
}

export function read(failed: boolean): boolean {
  return select(failed) === observed();
}
