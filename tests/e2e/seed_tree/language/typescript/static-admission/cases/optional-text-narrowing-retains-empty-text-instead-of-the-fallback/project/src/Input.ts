interface Copy { label?: string }
export function run(data: Copy): string {
    const value = data.label;
    if (value === undefined) return "default";
    return value;
}
