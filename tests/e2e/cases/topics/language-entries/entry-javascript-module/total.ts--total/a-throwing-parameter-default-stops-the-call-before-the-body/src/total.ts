function required(): number {
    throw new TypeError("default failed");
}

function amount(value: number = required()): number {
    return value;
}

export function total(): number {
    return amount();
}
