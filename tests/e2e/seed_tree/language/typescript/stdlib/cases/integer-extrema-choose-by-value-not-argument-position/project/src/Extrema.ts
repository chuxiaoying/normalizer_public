import * as Std from "@normalizer/stdlib";

export function compute(negative: boolean): number {
  const selected = negative ? -9 : 7;
  return Std.min(selected, -4) - Std.max(selected, -4);
}
