/** @N entryState */
const state = {total: 0, ready: false};
type Line = { memo: string | null };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  state.ready = true;
  let total: number;
  /* @normalizer-ir total = count from rows as row yield row.memo */
  state.total = total;
}
