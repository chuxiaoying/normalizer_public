export function read(value: unknown): string {
  if (typeof value === "string") return value;
  return "pending";
}
