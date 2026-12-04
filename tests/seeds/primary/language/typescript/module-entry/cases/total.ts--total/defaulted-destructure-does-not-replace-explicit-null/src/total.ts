type Label = { value: string | null };
export function total(input: Label): string | null {
    const { value = "fallback" } = input;
    return value;
}
