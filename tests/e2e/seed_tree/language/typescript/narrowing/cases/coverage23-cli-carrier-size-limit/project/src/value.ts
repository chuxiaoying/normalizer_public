export function read(value: unknown): string { if (typeof value !== "string") throw new TypeError("Expected bounded carrier text"); return value; }
