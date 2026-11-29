function select(enabled: boolean): ((value: number) => number) | null {
    return enabled ? (value: number) => value : null;
}

function failFallback(): number {
    throw new TypeError("fallback");
}

export function total(enabled: boolean, value: number): number {
    return select(enabled)?.(value) ?? failFallback();
}
