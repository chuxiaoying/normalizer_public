import * as N from "@normalizer/stdlib";
export function pair(enabled: boolean, estimate: number): readonly number[] {
    const stamp = N.currentTimeMillis();
    return [enabled ? stamp : estimate, enabled ? 8 : 9];
}
