/** @N entryState */
const state = {total: 0};

interface Reader { read(): Promise<number>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const first = await reader.read();
  const second = await reader.read();
  state.total = (first + 0.125) + (second + 0.375);
}
