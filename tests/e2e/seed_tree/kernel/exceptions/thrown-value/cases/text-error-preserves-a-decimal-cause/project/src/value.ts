export function read(value: unknown): string {
  if (typeof value !== "string") throw new TypeError("Expected text", {cause: 1.25});
  return value;
}
