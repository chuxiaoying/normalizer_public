import { plusOne } from "./helper.ts";
export function run(value: number): number {
  const calculator = { add(input: number): number { return plusOne(input); } };
  return calculator.add(value);
}
