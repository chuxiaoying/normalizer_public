import { adjust } from "./lazy.js";
export function quote(amount: number): number {
    return adjust(amount);
}
