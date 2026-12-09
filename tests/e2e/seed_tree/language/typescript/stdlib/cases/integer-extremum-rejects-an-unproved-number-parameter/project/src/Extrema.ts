import * as Std from "@normalizer/stdlib";

export function compute(value: number): number {
  return Std.max(value, 0);
}
