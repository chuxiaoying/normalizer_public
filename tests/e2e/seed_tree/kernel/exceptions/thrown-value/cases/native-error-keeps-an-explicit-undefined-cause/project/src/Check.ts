export function check(blocked: boolean): number {
    if (blocked) throw new Error("text required", { cause: undefined });
    return 1;
}
