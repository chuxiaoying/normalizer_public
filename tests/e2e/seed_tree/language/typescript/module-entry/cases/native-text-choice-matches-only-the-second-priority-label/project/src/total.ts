export function total(urgent: boolean, queued: boolean): boolean {
    const label: string = urgent ? "urgent" : queued ? "queued" : "idle";
    return label === "queued";
}
