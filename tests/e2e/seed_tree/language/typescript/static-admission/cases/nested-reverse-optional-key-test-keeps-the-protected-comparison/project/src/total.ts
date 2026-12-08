interface Box { units?: number; }

export function total(data: Box): number {
    return "units" in data ? (undefined !== data.units ? 7 : 5) : 3;
}
