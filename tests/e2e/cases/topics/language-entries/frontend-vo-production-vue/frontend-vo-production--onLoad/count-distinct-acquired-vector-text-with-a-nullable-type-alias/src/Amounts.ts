/** @N entryState */
const state = {total: 0};
type Memo = string | null;
type Line = { memo: Memo };
interface Reader { read(): Promise<Line[]>; }
/** @N external */
declare const reader: Reader;

export async function onLoad(): Promise<void> {
  const rows = await reader.read();
  let total: number;
  /* @normalizer-ir total = count distinct from rows as row yield row.memo */
  state.total = total;
}
