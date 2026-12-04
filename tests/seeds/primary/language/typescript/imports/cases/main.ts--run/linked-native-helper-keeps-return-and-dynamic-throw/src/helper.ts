export function read(value: number, reason: string): number {
    if (value === 0) throw new Error(reason + "!");
    return value;
}
