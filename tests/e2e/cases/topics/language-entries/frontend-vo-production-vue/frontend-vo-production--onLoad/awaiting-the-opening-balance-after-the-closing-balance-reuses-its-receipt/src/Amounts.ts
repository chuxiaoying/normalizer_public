/** @N entryState */
const state = { total: 0 };
interface Reader { read(slot: number): Promise<number>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const previous = reader.read(3);
  const current = reader.read(4);
  const opening = await previous;
  const closing = await current;
  const checkedOpening = await previous;
  state.total = closing + (checkedOpening - opening);
}
