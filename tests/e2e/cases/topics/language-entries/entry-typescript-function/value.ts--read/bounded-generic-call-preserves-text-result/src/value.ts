export function read<Tag>(value: unknown): string {
    if (value === "retry") return read<"confirmation">("ready");
    return "ready";
}
