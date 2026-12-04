/** @N entryState */
const state = {total: 0};
interface Reader { read(): Promise<number>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const task = reader.read();
  const first = await task;
  state.total = first + 0.125;
  const second = await task;
  state.total = second + 0.25;
}
