interface Box { units?: number; }
export function total(data: Box, count: number): number {
    return "units" in data && count === 0 ? 5
        : "units" in data ? 7 : 3;
}
