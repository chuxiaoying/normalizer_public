export function fallback(enabled: boolean, value: unknown): unknown {
  return enabled ? value : 3;
}
