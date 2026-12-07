interface Mode { active?: boolean }
export function run(data: Mode): boolean {
    const value = data.active;
    if (value === undefined) return true;
    return value;
}
