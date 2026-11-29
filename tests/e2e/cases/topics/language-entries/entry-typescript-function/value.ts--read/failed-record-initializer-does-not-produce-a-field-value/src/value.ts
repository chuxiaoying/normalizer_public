function amount(): number {
    throw new Error("stop");
}
export function read(): number {
    const box = { amount: amount() };
    return box.amount;
}
