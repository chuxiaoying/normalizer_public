import { plusOne } from "./helper.ts";
type Another = import("./helper.ts").Value;
export function run(value:number):number {const n:Another=value; return plusOne(n);}
