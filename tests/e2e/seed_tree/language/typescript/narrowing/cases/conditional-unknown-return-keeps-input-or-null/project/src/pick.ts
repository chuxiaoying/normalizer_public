export function pick(enabled: boolean, value: unknown): unknown {
  return enabled ? value : null;
}
