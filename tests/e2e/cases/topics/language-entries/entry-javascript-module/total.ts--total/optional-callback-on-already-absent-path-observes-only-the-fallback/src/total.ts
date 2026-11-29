import * as N from "@normalizer/stdlib";

function select(enabled: boolean): ((value: number) => number) | null {
    return enabled ? (value: number) => value : null;
}

export function total(enabled: boolean): number {
    const callback = select(enabled);
    if (!enabled) return callback?.(N.currentTimeMillis()) ?? N.currentTimeMillis();
    return 0;
}
