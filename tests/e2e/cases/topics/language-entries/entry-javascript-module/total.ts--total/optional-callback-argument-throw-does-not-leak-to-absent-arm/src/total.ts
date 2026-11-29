function select(enabled: boolean): ((value: number) => number) | null {
    return enabled ? (value: number) => value : null;
}

function failArgument(): number {
    throw new TypeError("argument");
}

export function total(enabled: boolean): number {
    return select(enabled)?.(failArgument()) ?? 2;
}
