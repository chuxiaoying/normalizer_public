function select(): ((...values: string[]) => number) | null {
  return (value: string) => 1;
}
export function total(text: string): number {
  return select()?.(...text) ?? 2;
}
