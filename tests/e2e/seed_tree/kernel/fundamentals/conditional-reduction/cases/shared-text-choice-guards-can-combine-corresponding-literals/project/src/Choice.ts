export function label(first: boolean): string {
    const prefix = first ? "A" : "B";
    const suffix = !first ? "Y" : "X";
    return prefix + suffix;
}
