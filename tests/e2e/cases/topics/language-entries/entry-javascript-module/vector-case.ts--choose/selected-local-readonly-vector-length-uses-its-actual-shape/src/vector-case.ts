export function choose(keep: boolean): number {
  const slots: readonly number[] = keep ? [1, 2] : [3];
  return slots.length;
}
