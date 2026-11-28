import { read } from "./helper.ts";
export function run(value: number, reason: string): number {
    return read(value, reason);
}
