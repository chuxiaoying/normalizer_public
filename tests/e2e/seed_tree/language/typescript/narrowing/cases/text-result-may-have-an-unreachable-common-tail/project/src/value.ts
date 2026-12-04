export function read(value: unknown): string {
  if (typeof value === "string") { return value; } else { throw new TypeError("Expected text"); }
  return "unreachable";
}
