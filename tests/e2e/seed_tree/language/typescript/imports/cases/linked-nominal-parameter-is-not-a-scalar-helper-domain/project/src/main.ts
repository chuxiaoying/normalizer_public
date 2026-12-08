import {read, type Row} from "./helper";
export function run(x: number): number {
    const row: Row = {units: x};
    return read(row);
}
