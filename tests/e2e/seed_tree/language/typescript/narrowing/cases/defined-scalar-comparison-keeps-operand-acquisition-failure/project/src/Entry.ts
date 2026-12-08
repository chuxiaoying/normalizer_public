function acquire(value: number): number {
    if (value < 0) throw new Error("negative");
    return value;
}

export function read(value: number): boolean {
    return acquire(value) === undefined;
}
