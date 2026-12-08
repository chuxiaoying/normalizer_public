export function run(a: boolean, b: boolean, c: boolean): string {
    const left = a ? "A" : b ? "B" : "C";
    const right = c ? "1" : "2";
    return left + right;
}
