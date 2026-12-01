function select(): ((left: number, right: number) => number) | null {
  return (left: number, right: number) => left + right;
}
export function total(a: number, b: number): number {
  const pair = [a, b] as const;
  return select()?.(...pair) ?? 0;
}
