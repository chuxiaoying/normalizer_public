export function choose(available: boolean, units: number, fallback: number): number {
    return (available ? units : null) ?? fallback;
}
