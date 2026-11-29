import * as N from "@normalizer/stdlib";

function required(first: number): number {
  throw new TypeError("default failed");
}
function amount(
  submitted: number,
  first: number = N.currentTimeMillis(),
  second: number = required(first),
  third: number = N.currentTimeMillis(),
): number {
  return submitted + first + second + third + N.currentTimeMillis();
}
export function total(): number {
  return amount(N.currentTimeMillis());
}
