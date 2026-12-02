function label(): "string" { return "string"; }

export function read(value: unknown): string {
    if (label() === typeof value) {
        return value;
    }
    throw new TypeError("Expected text");
}
