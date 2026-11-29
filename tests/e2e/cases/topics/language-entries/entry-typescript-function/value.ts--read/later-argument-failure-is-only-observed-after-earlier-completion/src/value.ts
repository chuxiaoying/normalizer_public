function earlier(failed: boolean): number {
    if (failed) throw new Error("first");
    return 7;
}
function later(): number {
    throw new TypeError("later");
}
function combine(a: number, b: number): number {
    return a + b;
}
export function read(failed: boolean): number {
    return combine(earlier(failed), later());
}
