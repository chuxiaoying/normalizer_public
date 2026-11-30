export function total(base: number, fee: number): number {
    const components = [base, fee] as const;
    const snapshot = { ...components };
    return snapshot["0"] + snapshot["1"];
}
