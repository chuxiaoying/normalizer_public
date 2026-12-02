export function total(code: number, reason: string): number {
    if (code === 1) throw new Error("closed");
    if (code === 2) throw new TypeError(reason);
    return code;
}
