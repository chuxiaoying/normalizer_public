import * as ArrayOps from "@normalizer/stdlib";

export function size(values: readonly number[]): number {
  return ArrayOps.length([...values, 7]);
}
