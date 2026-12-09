export function adjust(amount: number): number {
    return amount + 1;
}
export async function unresolvedPrivatePath(): Promise<number> {
    const rules = await import("./rules.js");
    return rules.limit;
}
