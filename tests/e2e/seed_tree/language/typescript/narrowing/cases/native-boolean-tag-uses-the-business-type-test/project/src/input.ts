export function read(value: unknown): string {
    if (typeof value === "boolean") return "chosen";
    return "other";
}
