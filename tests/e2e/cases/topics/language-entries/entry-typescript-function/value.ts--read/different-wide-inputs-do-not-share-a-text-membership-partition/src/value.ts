export function read(left: unknown, right: unknown): string {
  if (left === "approved") return "release";
  if (right === "review") return "manual";
  throw new TypeError("unsupported");
}
