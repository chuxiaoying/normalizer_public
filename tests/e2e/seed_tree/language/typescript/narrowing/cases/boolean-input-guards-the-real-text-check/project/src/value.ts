export function read(value: unknown, enabled: boolean): string {
    if (!enabled) return "missing";
    if (typeof value === "string") return value;
    return "missing";
}
