export function matches(flag: boolean, label: string, units: number): boolean {
    return (flag ? label : units) === "ok";
}
