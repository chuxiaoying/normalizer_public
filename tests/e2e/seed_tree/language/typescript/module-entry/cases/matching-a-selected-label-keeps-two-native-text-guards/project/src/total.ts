export function total(mode: string, stage: string): boolean {
  const label = mode === "urgent" && stage === "open" ? "fast" : "slow";
  return label === "fast";
}
