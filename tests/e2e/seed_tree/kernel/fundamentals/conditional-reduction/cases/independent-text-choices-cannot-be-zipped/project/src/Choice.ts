export function label(first: boolean, second: boolean): string {
    const prefix = first ? "A" : "B";
    const suffix = second ? "X" : "Y";
    return prefix + suffix;
}
