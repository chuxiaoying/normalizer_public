export function read(present: boolean, label: string): string {
    const choice = present ? label : undefined;
    return choice === undefined ? "none" : choice;
}
