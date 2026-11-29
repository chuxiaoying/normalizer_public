function read(): string | null {
    throw new TypeError("read failed");
}

export function total(): string {
    return read() ?? "replacement";
}
