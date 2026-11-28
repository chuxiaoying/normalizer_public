export function read(value: unknown, reason: string): string {
  if (typeof value !== "string") throw new TypeError(reason + "!");
  return value;
}
