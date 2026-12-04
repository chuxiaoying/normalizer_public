export function read(value: unknown, label: string): string {
    if (value !== label) return "missing";
    return value;
}
