export function read(value: unknown, enabled: boolean): string {
    const fallback = "missing";
    if (false === enabled) return fallback;
    if (typeof value === "string") return value;
    return fallback;
}
