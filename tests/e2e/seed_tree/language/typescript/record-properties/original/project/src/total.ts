export function total(): boolean {
    const record: { memo?: number } = { memo: 1 };
    delete record.memo;
    return "memo" in record;
}
