export function read(value: unknown): string { if (typeof value === "number") return "numeric"; return "other"; }
