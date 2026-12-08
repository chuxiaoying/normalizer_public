export function read(value: unknown, enabled: boolean): string {
    if (enabled) {
        if (typeof value === "string") return value;
    }
    return "missing";
}
