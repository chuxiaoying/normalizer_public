import * as N from "@normalizer/stdlib";

export function normalized(N: string): string {
    return false ? N.trim() : N;
}
