import * as N from "@normalizer/stdlib";

function left(): number {
    const sampled = N.currentTimeMillis();
    throw new TypeError("left");
}

function right(): number {
    const sampled = N.currentTimeMillis();
    throw new TypeError("right");
}

export function total(enabled: boolean): number {
    return enabled ? left() : right();
}
