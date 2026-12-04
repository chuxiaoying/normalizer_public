function select(enabled: boolean): ((value: number) => number) | null {
    return enabled ? (value: number) => value : null;
}

function failArgument(): number {
    throw new TypeError("argument");
}

function failFallback(): number {
    throw new TypeError("fallback");
}

export function total(enabled: boolean): number {
    return select(enabled)?.(failArgument()) ?? failFallback();
}
