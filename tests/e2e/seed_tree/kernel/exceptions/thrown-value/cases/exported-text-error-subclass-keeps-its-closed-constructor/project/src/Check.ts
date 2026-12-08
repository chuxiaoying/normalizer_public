export class InputFailure extends TypeError {}

export function check(value: unknown): string {
    if (typeof value !== "string") throw new InputFailure("text required");
    return value;
}
