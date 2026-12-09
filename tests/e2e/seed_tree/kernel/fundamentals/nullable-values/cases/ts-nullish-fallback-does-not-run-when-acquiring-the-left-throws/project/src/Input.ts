import * as N from "@normalizer/stdlib";

function unavailable(): number | null {
    throw "no amount";
}
export function choose(): number {
    return unavailable() ?? N.currentTimeMillis();
}
