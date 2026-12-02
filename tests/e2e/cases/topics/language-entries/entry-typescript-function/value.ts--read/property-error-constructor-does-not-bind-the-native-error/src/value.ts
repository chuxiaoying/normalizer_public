export function read(value: unknown): string {
  if (typeof value !== "string") throw new globalThis.TypeError("Expected text");
  return value;
}
