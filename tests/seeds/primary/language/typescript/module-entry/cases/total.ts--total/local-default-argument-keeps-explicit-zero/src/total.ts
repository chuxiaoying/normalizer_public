function amount(value: number = 5): number {
    return value;
}
export function total(): number {
    return amount(undefined) + amount(0);
}
