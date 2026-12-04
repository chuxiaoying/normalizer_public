export function total(flag: boolean, units: number): number {
  const selected = flag ? {amount: units} : null;
  return selected?.amount ?? 0;
}
