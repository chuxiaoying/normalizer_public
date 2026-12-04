function read(stop: boolean): unknown {
    if (stop) throw new Error("read");
    return true;
}

export function total(stop: boolean): boolean {
    return read(stop) !== "true";
}
