function unavailable(): number | null {
    throw "no amount";
}
export function choose(): number {
    return unavailable() ?? 7;
}
