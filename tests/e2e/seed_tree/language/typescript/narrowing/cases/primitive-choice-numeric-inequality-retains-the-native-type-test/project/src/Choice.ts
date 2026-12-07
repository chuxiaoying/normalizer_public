export function matches(flag: boolean, units: number, label: string): boolean {
    return (flag ? units : label) !== 3;
}
