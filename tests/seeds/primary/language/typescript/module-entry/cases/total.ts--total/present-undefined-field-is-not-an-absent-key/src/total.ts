export function total(): boolean {
    const present = { memo: undefined };
    const absent: { memo?: number } = {};
    return "memo" in present && !("memo" in absent);
}
