import * as Std from "@normalizer/stdlib";

function check(stop: boolean): boolean {
  if (stop) throw new Error("blocked");
  return true;
}

export function compute(stop: boolean): number {
  return Std.max(check(stop) ? 3 : 9, Std.currentTimeMillis());
}
