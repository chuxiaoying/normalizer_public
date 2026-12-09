import type { Input } from "./contract.js";

export function run(b: Input): number {
    if (!("x" in b)) return 0;
    return b.x === undefined ? 1 : 2;
}
