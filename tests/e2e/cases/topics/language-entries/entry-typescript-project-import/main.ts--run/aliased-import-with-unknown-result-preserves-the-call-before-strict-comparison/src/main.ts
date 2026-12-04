import { read as flag } from "./read.js";

export function run(stop: boolean): boolean {
    return flag(stop) !== "true";
}
