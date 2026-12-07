export function read(value: unknown): string {
  if (typeof value !== "string") throw new TypeError("Expected text", {cause: 0});
  return value;
}
