import * as N from "@normalizer/stdlib";

function select(enabled: boolean, seed: number): ((value: number) => number) | null {
    return enabled ? (value: number) => seed + value : null;
}

export function total(enabled: boolean, seed: number): number {
    const callback = select(enabled, seed);
    if (enabled) return callback?.(N.currentTimeMillis()) ?? 2;
    return 0;
}
