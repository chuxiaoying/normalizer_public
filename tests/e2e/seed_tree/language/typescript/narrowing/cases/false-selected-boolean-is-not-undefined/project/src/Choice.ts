export function read(checked: boolean, left: number, right: number): boolean {
    const choice = checked ? left === right : undefined;
    return choice === undefined ? true : choice;
}
