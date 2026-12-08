export function read(first: boolean, second: boolean, price: number): number {
    const choice: number | undefined = first ? price : (second ? price + 2 : undefined);
    return choice === undefined ? 0 : choice;
}
