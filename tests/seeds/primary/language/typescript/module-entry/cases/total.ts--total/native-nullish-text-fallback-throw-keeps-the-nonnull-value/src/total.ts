function stop(): string {
    throw new TypeError("fallback");
}

export function total(memo: string | null): string {
    return memo ?? stop();
}
