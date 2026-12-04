export function total(x: number, enabled: boolean): boolean {
  return enabled && x >= 0.5 && x <= 0.50;
}
