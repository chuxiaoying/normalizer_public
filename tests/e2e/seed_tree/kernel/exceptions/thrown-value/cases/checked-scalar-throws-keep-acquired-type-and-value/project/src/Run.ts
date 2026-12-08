export function run(stage: number, code: number, reason: string, retry: boolean): number {
    const acquired = code + 1;
    if (stage === 1) throw acquired;
    if (stage === 2) throw reason;
    if (stage === 3) throw retry;
    return 1;
}
