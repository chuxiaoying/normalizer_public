/** @N entryState */
const state = {total: 0};
interface Reader { read(slot: number): Promise<number>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const subtotalRequest = reader.read(1);
  const totalRequest = reader.read(2);
  const second = await totalRequest;
  const first = await subtotalRequest;
  state.total = second - first;
}
