import * as N from "@normalizer/stdlib";

export function join(): readonly number[] {
  const tuple = [N.currentTimeMillis(), 2] as const;
  return N.vectorConcat(tuple, [N.currentTimeMillis(), 2] as const);
}
