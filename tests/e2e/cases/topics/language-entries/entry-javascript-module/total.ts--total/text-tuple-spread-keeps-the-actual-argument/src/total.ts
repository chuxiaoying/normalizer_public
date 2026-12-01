function first(value: string): string { return value; }
export function total(): boolean {
  const words = ["x"] as const;
  return first(...words) === "x";
}
