import * as N from "@normalizer/stdlib";

function decision(): boolean {
    throw new Error("not available");
}

export function total(value: number): number {
    const callback = () => value + N.currentTimeMillis();
    return decision() ? callback() : 0;
}
