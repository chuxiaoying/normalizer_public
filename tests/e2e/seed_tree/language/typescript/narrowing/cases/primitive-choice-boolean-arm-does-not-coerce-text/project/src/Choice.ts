export function matches(flag: boolean, label: string): boolean {
    return (flag ? label : false) === false;
}
