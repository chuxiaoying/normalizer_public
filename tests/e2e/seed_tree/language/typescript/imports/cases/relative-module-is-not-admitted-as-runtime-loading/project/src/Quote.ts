export async function quote(amount: number): Promise<number> {
    const rules = await import("./rules.js");
    return rules.adjust(amount);
}
