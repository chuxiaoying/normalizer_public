function fail(): number {
  throw new TypeError("source unavailable");
}
export function read(failed: boolean): number {
  if (failed) {
    const projected = ({ value: fail() }).value;
    return projected;
  }
  return ({ value: 7 }).value;
}
