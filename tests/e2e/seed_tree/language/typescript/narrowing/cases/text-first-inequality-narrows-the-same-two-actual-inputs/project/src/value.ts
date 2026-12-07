export function read(value: unknown, label: string): string {
  if (label !== value) return "missing";
  return label;
}
