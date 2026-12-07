export function read(value: unknown): string {
  if (typeof value !== "string") throw new TypeError("Expected text", {cause: 17});
  return value;
}
