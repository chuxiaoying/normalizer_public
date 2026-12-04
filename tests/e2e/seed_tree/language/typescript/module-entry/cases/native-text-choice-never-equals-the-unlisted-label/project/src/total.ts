export function total(active: boolean): boolean {
    const label: string = active ? "active" : "inactive";
    return label === "paused";
}
