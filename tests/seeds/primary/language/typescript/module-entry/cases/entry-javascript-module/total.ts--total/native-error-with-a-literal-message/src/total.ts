export function total(code: number): number {
  if (code === 1) throw new TypeError("invalid");
  return code;
}
