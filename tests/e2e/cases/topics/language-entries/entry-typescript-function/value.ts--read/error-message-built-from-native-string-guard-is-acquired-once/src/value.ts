export function read(value: unknown, label: string): string {
  if (typeof value !== "string") throw new TypeError(label.length > 0 ? label : "Expected text");
  return value;
}
