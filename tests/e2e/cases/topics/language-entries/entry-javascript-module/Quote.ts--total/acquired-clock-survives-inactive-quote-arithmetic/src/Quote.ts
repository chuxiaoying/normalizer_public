import * as N from "@normalizer/stdlib";

export function total(
    preferred: boolean, amount: number, primaryAllowed: boolean, backupAllowed: boolean
): number {
  const measured = N.currentTimeMillis();
  const quote = preferred ? {amount: amount, fee: 2} : {amount: 11, fee: 3};
  if ((preferred ? primaryAllowed : backupAllowed) &&
      (preferred ? !primaryAllowed : !backupAllowed)) {
    return quote.amount + quote.fee;
  }
  return measured;
}
