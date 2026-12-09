import * as N from "@normalizer/stdlib";

function left(stop: boolean): readonly number[] {
  if (stop) throw new Error("blocked");
  return [1, N.currentTimeMillis()];
}

export function join(stop: boolean): readonly number[] {
  return N.vectorConcat(left(stop), [N.currentTimeMillis(), 1]);
}
