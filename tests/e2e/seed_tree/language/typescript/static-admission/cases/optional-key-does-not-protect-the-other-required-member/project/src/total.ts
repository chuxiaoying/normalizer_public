interface Box { units?: number; }
interface Maybe { units: number | undefined; }
export function total(first: Box, second: Maybe): number {
    return "units" in first && second.units === undefined ? 5
        : "units" in first ? 7 : 3;
}
