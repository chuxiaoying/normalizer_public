function unavailableDecision(): boolean {
    throw new Error("not available");
}

export function total(value: number): number {
    const callback = () => value;
    return unavailableDecision() ? callback() : 0;
}
