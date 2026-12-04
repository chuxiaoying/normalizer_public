export function total(ready: boolean, incoming: string, expected: string | null, active: boolean): boolean {
    const selected = ready ? incoming : null;
    return selected === expected && active;
}
