type Line = { id: number };
interface Reader {
    fetch(): Promise<Line[]>;
}
/** @N external */
declare const reader: Reader;
/** @N entryState */
const state = { amount: "" };

export async function onLoad(): Promise<void> {
    const rows = await reader.fetch();
    let total: string;
    /* @normalizer-ir total = count from rows as row */
    state.amount = total;
}
