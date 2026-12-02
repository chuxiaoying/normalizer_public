import { plusOne } from "./helper.ts";
import { plusTwo } from "./other.ts";
export function run(value: number): number { return plusTwo(plusOne(value)); }
