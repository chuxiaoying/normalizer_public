/** @N entryState */
const state = { total: 0 };
interface Reader { read($limit: number): Promise<number>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(limit: number): Promise<void> {
  const amount = await reader.read(limit);
  state.total = amount;
}
