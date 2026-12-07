export function labels(label: string): ReadonlyMap<string, string> {
    return new Map([
        ["z", "old"], ["a", "kept"], ["z", "new"], [label, "ready"]
    ]);
}
