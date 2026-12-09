export function run(b: { x?: number | undefined }): number {
    if (!("x" in b)) return 0;
    return b.x === undefined ? 1 : 2;
}
