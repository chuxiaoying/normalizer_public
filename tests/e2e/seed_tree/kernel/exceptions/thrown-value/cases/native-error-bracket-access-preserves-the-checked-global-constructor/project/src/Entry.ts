export function check(value: unknown): string { if (typeof value !== "string") throw new globalThis["TypeError"]("text required"); return value; }
