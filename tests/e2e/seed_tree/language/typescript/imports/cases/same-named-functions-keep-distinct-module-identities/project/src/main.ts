import { adjust } from "./helper.js";
import { adjust as other } from "./second.js";
export function run(value: number): number { return other(adjust(value)); }
