function earlier(): number {
    throw new Error("first field");
}
function later(): number {
    throw new TypeError("second field");
}
export function read(): number {
    const box = { ignored: earlier(), amount: later() };
    return box.amount;
}
