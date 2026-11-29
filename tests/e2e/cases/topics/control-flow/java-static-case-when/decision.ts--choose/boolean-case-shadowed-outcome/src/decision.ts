export function choose(p: boolean, q: boolean): number {
    return (p ? 11 : (q ? (p ? 91 : 23) : 11));
}
