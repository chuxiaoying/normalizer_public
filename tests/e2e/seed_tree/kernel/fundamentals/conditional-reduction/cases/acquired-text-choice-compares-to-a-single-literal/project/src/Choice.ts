export function matches(preferred: boolean): boolean {
    return (preferred ? "priority" : "normal") === "priority";
}
