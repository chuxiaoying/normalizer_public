export function total(code: number, message: string): number {
  if (code === 0) throw new Error(message);
  return code;
}
