export function choose(p: boolean, q: boolean, r: boolean, g: boolean): number {
    return (p ? 11 : (q ? 23 : ((r || g) ? 11 : 37)));
}
