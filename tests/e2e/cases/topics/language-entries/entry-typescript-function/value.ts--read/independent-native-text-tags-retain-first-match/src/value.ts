export function read(left: unknown, right: unknown): string {
    if (typeof left === "string") return "release";
    if (typeof right === "string") return "manual";
    throw new TypeError("unsupported");
}
