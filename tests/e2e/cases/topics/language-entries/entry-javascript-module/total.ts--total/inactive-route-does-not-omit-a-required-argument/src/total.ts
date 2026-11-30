function charge(base: number, amount: number): number {
  if (amount < 0) throw new Error("negative quote");
  return base + amount;
}

export function total(
  preferred: boolean, amount: number, primaryAllowed: boolean,
  backupAllowed: boolean, fallback: number
): number {
  const quote = preferred ? { amount: amount } : { amount: 11 };
  if (
    (preferred ? primaryAllowed : backupAllowed) &&
    (preferred ? !primaryAllowed : !backupAllowed)
  ) {
    return charge(fallback, quote.amount);
  }
  return fallback;
}
