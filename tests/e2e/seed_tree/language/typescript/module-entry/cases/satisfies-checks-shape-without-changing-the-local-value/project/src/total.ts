export function total(): number {
    const entry = { key: "count", value: 4 } satisfies { key: "count" | "text"; value: number };
    return entry.value;
}
