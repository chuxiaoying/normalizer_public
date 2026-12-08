export function read(value: unknown): string {
    if (typeof value === "undefined") return "chosen";
    return "other";
}
