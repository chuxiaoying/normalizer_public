export function selected(available: boolean, units: number): number | null {
    return available ? null : units;
}
