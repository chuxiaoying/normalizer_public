type Fee = { fee: number };

export function total(discounted: boolean): number {
  const quote: Fee = discounted ? { fee: 2 } : { fee: 4 };
  const copied = { ...quote };
  return copied.fee;
}
