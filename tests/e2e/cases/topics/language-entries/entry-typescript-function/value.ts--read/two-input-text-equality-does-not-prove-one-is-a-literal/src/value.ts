export function read(value: unknown, label: string): string {
  if (value === label) return label;
  return "missing";
}
