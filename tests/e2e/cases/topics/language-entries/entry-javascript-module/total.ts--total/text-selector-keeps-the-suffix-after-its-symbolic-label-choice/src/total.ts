export function total(mode: string, local: string): string {
    const label: string = mode === "ready" ? local : "idle";
    return label + "!";
}
