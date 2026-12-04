import * as N from "@normalizer/stdlib";

export function total(raw: string): number {
    const approved = N.trim(raw) === "approved";
    const multiplier = approved ? 3 : 5;
    return multiplier * multiplier;
}
