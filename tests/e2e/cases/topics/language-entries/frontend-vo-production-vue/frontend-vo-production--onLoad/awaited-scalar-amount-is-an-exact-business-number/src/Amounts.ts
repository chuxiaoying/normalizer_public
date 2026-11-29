/** @N entryState */
const state = {total: 0};

interface Reader { read(): Promise<number>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const amount = await reader.read();
  state.total = amount + 0.5;
}
