class BillingError extends Error {}
export function run(enabled: boolean): number {
    if (enabled) throw new BillingError("payment unavailable");
    return 0;
}
