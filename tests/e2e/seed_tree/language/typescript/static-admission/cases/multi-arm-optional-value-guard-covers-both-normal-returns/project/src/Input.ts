interface Quote { first?: number; second?: number }
export function run(data: Quote, preferFirst: boolean): number {
    const units = preferFirst ? data.first : data.second;
    if (units !== undefined) return 1;
    return 17;
}
