export function missing(accept: boolean, value: unknown): unknown {
  if (accept) return value;
  return undefined;
}
