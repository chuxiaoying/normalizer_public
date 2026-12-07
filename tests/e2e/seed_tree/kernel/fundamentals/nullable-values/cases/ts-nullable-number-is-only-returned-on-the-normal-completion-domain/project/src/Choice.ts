export function selected(available: boolean, units: number): number | null {
    if (!available) throw "unavailable";
    return units === 0 ? null : units;
}
