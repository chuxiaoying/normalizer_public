export function checked(ok: boolean, amount: number): number {
    if (!ok) throw new TypeError("Rejected", {cause: amount});
    return amount;
}
