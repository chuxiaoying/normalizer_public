export function total(
  preferred: boolean, amount: number, primaryAllowed: boolean, backupAllowed: boolean
): number {
  const quote = preferred ? { amount: amount } : { amount: 11 };
  if (
    (preferred ? primaryAllowed : backupAllowed) &&
    (preferred ? !primaryAllowed : !backupAllowed)
  ) {
    return quote.amount;
  }
  return 7;
}
