function cause(trusted: boolean): number {
    if (!trusted) throw "no cause";
    return 7;
}
export function checked(ok: boolean, trusted: boolean): number {
    if (!ok) throw new TypeError("Rejected", {cause: cause(trusted)});
    return 0;
}
