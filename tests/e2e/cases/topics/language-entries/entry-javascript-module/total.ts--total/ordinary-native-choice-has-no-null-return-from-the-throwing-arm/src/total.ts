function stop(): number {
    throw new TypeError("selected");
}

export function total(enabled: boolean, value: number): number {
    return enabled ? stop() : value;
}
