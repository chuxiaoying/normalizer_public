export function read(input: unknown, paused: boolean): number {
    if (paused) throw new Error("paused");
    if (input === "priority") return 13;
    if (input === "standard") return 21;
    throw new Error("unsupported");
}
