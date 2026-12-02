export function total(remove: boolean): boolean {
    const item: { memo?: number } = { memo: 17 };
    if (remove) delete item.memo;
    return "memo" in item;
}
