import * as N from "@normalizer/stdlib";
export function pair(timed: boolean, deadline: number, estimate: number): readonly number[] {
    const allowed = timed && N.currentTimeMillis() > deadline;
    return allowed ? [1, estimate] : [1, 9];
}
