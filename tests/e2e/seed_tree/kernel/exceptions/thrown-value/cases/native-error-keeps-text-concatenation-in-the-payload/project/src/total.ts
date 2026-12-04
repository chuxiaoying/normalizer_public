export function total(code: number, message: string): number {
  if (code === 1) throw new TypeError("bad:" + message);
  return code;
}
