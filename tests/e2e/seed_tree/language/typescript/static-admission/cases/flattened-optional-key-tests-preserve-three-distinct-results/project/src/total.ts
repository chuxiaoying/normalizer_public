interface Box { units?: number; }

export function total(data: Box): number {
    return "units" in data && data.units === undefined ? 5
        : "units" in data ? 7 : 3;
}
