export function read(value: unknown): string {
  if (typeof value !== "string") { const message = "Expected text"; throw new TypeError(message); }
  return value;
}
