export function total(): number {
    const {units, ...remaining} = {units: 3, other: 2};
    return "units" in remaining ? -1 : units + remaining.other;
}
