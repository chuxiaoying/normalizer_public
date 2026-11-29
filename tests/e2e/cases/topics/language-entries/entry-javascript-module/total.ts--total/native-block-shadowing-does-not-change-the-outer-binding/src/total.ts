export function total(x: number): number {
  const delta = 3;
  {
    const delta = 4;
    if (x < 0) return x + delta;
  }
  return x + delta;
}
