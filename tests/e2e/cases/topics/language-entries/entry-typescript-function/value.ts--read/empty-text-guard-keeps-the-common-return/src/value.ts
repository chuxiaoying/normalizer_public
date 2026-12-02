export function read(value: unknown): string {
  if (typeof value === "string") {} else { throw new TypeError("Expected text"); }
  return value;
}
