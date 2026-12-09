import * as Std from "@normalizer/stdlib";

export function compute(): number {
  const saved = Std.currentTimeMillis();
  return Std.max(saved, saved);
}
