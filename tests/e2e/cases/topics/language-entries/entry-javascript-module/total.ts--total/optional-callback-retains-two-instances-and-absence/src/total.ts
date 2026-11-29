function select(accept: boolean, prefer: boolean, seed: number): ((value: number) => number) | null {
    return accept ? (prefer ? (value: number) => seed - value : (value: number) => value - seed) : null;
}

export function total(accept: boolean, prefer: boolean, seed: number, value: number): number {
    return select(accept, prefer, seed)?.(value) ?? 2;
}
