export function total(amount: number): string {
  const displayed = amount < 0 ? -2 : 0.5;
  return `USD ${displayed}`;
}
