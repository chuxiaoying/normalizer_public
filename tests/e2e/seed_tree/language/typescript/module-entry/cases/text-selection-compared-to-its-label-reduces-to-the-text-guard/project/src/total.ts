export function total(mode: string): boolean {
  const label = mode === "urgent" ? "high" : "normal";
  return label === "high";
}
