function required(): string {
    throw new TypeError("factory failed");
}

function selectCallback(seed: string): ((value: number) => number) | null {
    return null;
}

export function total(): number {
    return selectCallback(required())?.(7) ?? 2;
}
