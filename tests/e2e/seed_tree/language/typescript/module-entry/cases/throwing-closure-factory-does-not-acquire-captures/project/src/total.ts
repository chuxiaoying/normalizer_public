function unavailableDecision(): boolean {
    throw new Error("not available");
}

function chooseCallback(seed: number): (() => number) | null {
    return unavailableDecision() ? () => seed : null;
}

export function total(seed: number): number {
    return chooseCallback(seed)?.() ?? 0;
}
