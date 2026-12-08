export function read(value: unknown): string {
    const fallback: string = "missing";
    if (typeof value === "string") return value;
    return fallback;
}
