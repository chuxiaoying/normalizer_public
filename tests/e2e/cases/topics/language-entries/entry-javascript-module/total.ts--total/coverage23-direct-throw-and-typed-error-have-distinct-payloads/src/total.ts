export function total(blocked: boolean, reason: string): number {
    if (blocked) throw "blocked";
    throw new Error(reason);
}
