import * as Std from "@normalizer/stdlib";

export function compute(observe: boolean): number {
  return Std.min(observe ? Std.currentTimeMillis() : -4,
    Std.length([Std.currentTimeMillis(), "note"] as const));
}
