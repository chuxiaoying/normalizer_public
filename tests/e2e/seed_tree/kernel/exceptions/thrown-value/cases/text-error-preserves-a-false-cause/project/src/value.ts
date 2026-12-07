export function read(value: unknown): string {
  if (typeof value !== "string") throw new TypeError("Expected text", {cause: false});
  return value;
}
