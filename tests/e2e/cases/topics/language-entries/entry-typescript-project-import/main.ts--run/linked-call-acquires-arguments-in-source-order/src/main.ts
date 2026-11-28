import * as N from "@normalizer/stdlib";
import { compute } from "./helper.js";
export function run(): number {
  return compute(N.currentTimeMillis(), N.currentTimeMillis());
}
