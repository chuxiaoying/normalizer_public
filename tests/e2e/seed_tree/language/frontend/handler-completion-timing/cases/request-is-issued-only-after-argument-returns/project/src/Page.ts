class ReadError extends Error {}
interface Reader {
    /** @N rejects ReadError */
    read(id: number): Promise<number>;
}
/** @N external */
declare const reader: Reader;

function checkId(invalid: boolean): number {
    if (invalid) throw "invalid id";
    return 7;
}

export function onQuery(invalid: boolean): void {
    reader.read(checkId(invalid));
}
