/** @N entryState */
const state = { total: 0 };

type Quote = { detail: void };
interface Reader {
    read(): Promise<Quote>;
}

/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
    const quote = await reader.read();
    state.total = 1;
}
