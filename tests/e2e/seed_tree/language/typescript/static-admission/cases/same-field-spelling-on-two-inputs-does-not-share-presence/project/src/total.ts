interface Box { units?: number; }

export function total(first: Box, second: Box): number {
    return "units" in first && second.units === undefined ? 5
        : "units" in first ? 7 : 3;
}
