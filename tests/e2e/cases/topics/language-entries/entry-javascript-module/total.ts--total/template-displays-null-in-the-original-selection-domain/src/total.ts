export function total(show: boolean, first: string | null): string {
  const label = show ? first : null;
  return `status:${label}`;
}
