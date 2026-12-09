export function total(): number {
    let offset = 1;
    const read = (): number => offset;
    const first = read();
    offset = 4;
    return 10 * first + read();
}
