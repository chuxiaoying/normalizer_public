export function total(): string {
    const entry = { key: "count", value: "four" } satisfies { key: "count" | "text"; value: number };
    return entry.value;
}
