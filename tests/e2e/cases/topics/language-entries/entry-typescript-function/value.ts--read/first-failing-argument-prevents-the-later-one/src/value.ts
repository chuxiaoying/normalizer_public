function earlier(): number {
    throw new Error("first");
}
function later(): number {
    throw new TypeError("later");
}
function combine(a: number, b: number): number {
    return a + b;
}
export function read(): number {
    return combine(earlier(), later());
}
