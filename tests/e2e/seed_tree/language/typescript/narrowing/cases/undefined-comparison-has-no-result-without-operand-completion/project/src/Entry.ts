function acquire(): number {
    throw new Error("not acquired");
}

export function read(): boolean {
    return acquire() !== undefined;
}
