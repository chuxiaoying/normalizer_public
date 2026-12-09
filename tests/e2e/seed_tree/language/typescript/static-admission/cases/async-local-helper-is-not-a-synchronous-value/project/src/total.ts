import * as N from "@normalizer/stdlib";

async function inner(n: number): Promise<number> {
    N.currentTimeMillis();
    return n + 1;
}

export function total(n: number): number {
    const pending = inner(n);
    return n;
}
