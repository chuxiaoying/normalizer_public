export function total(flag: boolean, left: number, right: number): number {
  const chosen = flag ? {amount: left} : {amount: right};
  return chosen.amount;
}
