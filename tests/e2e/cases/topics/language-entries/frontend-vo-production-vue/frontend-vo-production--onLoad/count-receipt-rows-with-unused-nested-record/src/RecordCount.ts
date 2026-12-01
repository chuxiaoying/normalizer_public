/** @N entryState */
const state = { total: 0 };
type Child = { id: number };
type Item = { child: Child };
interface Reader { read(): Promise<Item[]>; }
/** @N external */
declare const reader: Reader;
export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let total: number;
  /* @normalizer-ir total = count from rows as row */
  state.total = total;
}
