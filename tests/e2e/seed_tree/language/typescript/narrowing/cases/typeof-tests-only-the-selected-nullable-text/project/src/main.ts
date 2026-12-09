export function run(first: boolean, left: string | null, right: string | null): boolean {
    return typeof (first ? left : right) === "string";
}
