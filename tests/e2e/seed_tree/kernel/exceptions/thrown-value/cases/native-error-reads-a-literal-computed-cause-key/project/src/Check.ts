export function check(blocked: boolean): number {
    if (blocked) throw new Error("text required", { ["cause"]: false });
    return 1;
}
