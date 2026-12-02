export function read(value: unknown, enabled: boolean): string {
  if (typeof value !== "string") throw new TypeError("Expected text");
  return value;
}
