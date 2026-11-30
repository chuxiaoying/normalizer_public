import * as N from "@normalizer/stdlib";

export function normalized(left: string, fallback: string, right: string): string {
    if (N.defaultIfBlank(left, fallback) === "ready") return "release";
    if (right === "review") return "manual";
    throw new TypeError("unsupported");
}
